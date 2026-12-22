"""Local macOS controls for the memory portions of VER-002, VER-003 and VER-006.

Run with python3 -B memory_controls.py. No product launch or installation.
"""
import json
import plistlib
import select
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from memory_summary import LIMIT, summarize

HERE = Path(__file__).resolve().parent
SAMPLER = [sys.executable, '-B', HERE / 'perf-sampler.py']
MIB = 1024**2


def build(folder):
    # Direct execution of the command-line host. launchd finds only its
    # embedded private XPC helper, and drops the connection with the host.
    host = folder / 'StandIn.app/Contents'
    identifier = 'org.swbpipe.memory-control'
    service = host / f'XPCServices/{identifier}.xpc/Contents'
    for root in (host, service):
        info = dict(CFBundleIdentifier=identifier + '.host', CFBundleExecutable='standin',
                    CFBundleVersion='1', CFBundlePackageType='APPL')
        flags = ['-fblocks', '-Wall', '-Wextra', '-Werror']
        if root == service:
            flags.append('-DSERVICE')
            info.update(CFBundleIdentifier=identifier, CFBundlePackageType='XPC!',
                        XPCService={'ServiceType': 'Application', 'RunLoopType': 'dispatch_main'})
        (root / 'MacOS').mkdir(parents=True)
        (root / 'Info.plist').write_bytes(plistlib.dumps(info))
        subprocess.run(['clang', *flags, HERE / 'memory_standin.c', '-o', root / 'MacOS/standin'],
                       check=True, timeout=20)
    return host / 'MacOS/standin'


def read(app, command=None):
    if command:
        app.stdin.write(command)
        app.stdin.flush()
    if not select.select([app.stdout], [], [], 4)[0]:
        raise TimeoutError('stand-in did not answer')
    line = app.stdout.readline()
    if not line:
        raise RuntimeError('stand-in exited')
    return list(map(int, line.split()))


def next_sample(path, previous=0):
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if path.exists():
            lines = path.read_bytes().split(b'\n')[:-1]
            if len(lines) >= 2:
                sample = json.loads(lines[-1])
                if sample['fromMs'] > previous:
                    return sample['t']
        time.sleep(0.002)
    raise TimeoutError('no fresh sample')


def trial(folder, binary, mode):
    path = folder / (mode + '.jsonl')
    transient = mode in ('short', 'brief', 'request', 'overlap')
    interval = 200 if transient else 20
    baseline = subprocess.check_output([*SAMPLER, '--baseline'], text=True, timeout=4)
    with subprocess.Popen([binary, mode], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as app:
        try:
            ids = read(app)
            worker = ids[0]
            args = [*SAMPLER, '--baseline', baseline, '--app-pid', str(app.pid),
                    '--interval-ms', str(interval), '--out', path]
            with subprocess.Popen(args) as sampler:
                try:
                    start = next_sample(path)
                    idle = next_sample(path, start)
                    if transient:
                        unloaded = read(app, b'-')
                        idle = next_sample(path, idle)
                        times = read(app, b'+')
                        begin, finish = times[0], times[1 if mode == 'brief' else 2]
                        if mode == 'request':
                            start = times[1]  # allocation held at request
                        end = next_sample(path, idle)
                        assert idle <= begin < finish < end and finish - begin < interval, times
                        assert times[-1] - unloaded[-1] >= (16 if mode == 'overlap' else 8) * MIB
                    else:
                        assert read(app, b'+') == ids
                        loaded = next_sample(path, time.time_ns() // 1_000_000)
                        end = next_sample(path, loaded)
                        assert read(app, b'-') == ids
                        released = next_sample(path, time.time_ns() // 1_000_000)
                        last = next_sample(path, released)
                        if mode == 'child':
                            duplicate = subprocess.run(args, capture_output=True, timeout=3)
                            assert duplicate.returncode and b'FileExistsError' in duplicate.stderr
                        if mode == 'grandchild':
                            app.stdin.close()
                            assert app.wait(timeout=3) == 0
                            assert sampler.wait(timeout=3) == 0
                finally:
                    sampler.terminate()
                    assert sampler.wait(timeout=3) == 0
        finally:
            app.stdin.close()
            assert app.wait(timeout=4) == 0

    records = [json.loads(line) for line in path.read_text().splitlines()]
    result = json.loads(subprocess.check_output(
        [*SAMPLER, '--summarize', path, '--start', str(start), '--end', str(end),
         '--worker', str(worker)], timeout=4))
    measured = [s for s in records[1:-1] if start <= s['t'] <= end]
    by_pid = [{p['pid']: p for p in s['p']} for s in measured]
    assert all(worker in p and app.pid in p for p in by_pid)
    assert result['peakWithServicesBytes'] == max(
        sum(p['footprintBytes'] for p in s.values()) for s in by_pid)
    assert result['verdict'] == 'not shown either way' and not result['everyProcessObserved']
    assert result['upperBoundBytes'] is None and result['lifetimeMaxSumBytes'] is None
    if transient:
        if mode == 'brief':
            observed = next(p for p in result['processes'] if p['pid'] == worker)
            assert observed['lifetimeMaxBytes'] == times[-1]
            assert result['peakBytes'] < 8 * MIB
        else:
            assert all(pid not in s for pid in times[3:5] for s in by_pid)
            assert (times[4] != 0) == (mode == 'overlap')
        print(mode, 'unannounced event', finish - begin, 'ms within', interval, 'ms,', result['verdict'])
        return

    base = summarize(records, start, idle, worker)
    after = summarize(records, released, last, worker)
    metric = 'peakBytes'
    if mode == 'service':
        _, service, parent = ids
        assert parent == 1
        # XPC can retain reply pages after release. Check the named helper's
        # own allocation and the exact concurrent sum, including that helper.
        for sample in records[1:-1]:
            helper, = [p for p in sample['p'] if p['pid'] == service]
            assert helper['ppid'] == 1 and helper['source'] == 'bundled XPC'
            if loaded <= sample['t'] <= end:
                assert helper['footprintBytes'] >= 64 * MIB
            elif sample['t'] <= idle or sample['t'] >= released:
                assert helper['footprintBytes'] < 64 * MIB
        assert result['peakBytes'] < 64 * MIB
        metric = 'peakWithServicesBytes'
        assert max(base[metric], after[metric]) < 64 * MIB <= result[metric]
    elif mode == 'mapped':
        assert max(s[worker]['rssBytes'] for s in by_pid) >= 64 * MIB
        assert result[metric] - base[metric] < 8 * MIB
    else:
        assert all((s[worker]['ppid'] == app.pid) == (mode == 'child') for s in by_pid)
        assert result[metric] - max(base[metric], after[metric]) >= 64 * MIB
    print(mode, 'bytes before, loaded, released', base[metric], result[metric], after[metric])


def summary_controls():
    def row(pid, source, size, high):
        return dict(pid=pid, bornUs=pid, source=source, name='standin', sameExecutable=True,
                    footprintBytes=size, lifetimeMaxBytes=high)

    records = [
        dict(appPid=1, intervalMs=20),
        dict(t=10, p=[row(1, 'app', LIMIT + 1, LIMIT + 1), row(4, 'descendant', 20, 20)]),
        dict(t=30, p=[row(1, 'app', 60, LIMIT + 1), row(2, 'descendant', 40, 40),
                      row(3, 'bundled XPC', 80, 80), row(5, 'descendant', None, None)]),
        dict(t=50, p=[row(1, 'app', 10, LIMIT + 1), row(2, 'descendant', 100, 120)]),
        dict(t=70, p=[row(1, 'app', LIMIT + 5, LIMIT + 5)]),
        dict(end=70),
    ]
    report = summarize(records, 15, 55, 2, 140)
    assert (report['peakBytes'], report['peakWithServicesBytes']) == (110, 180)
    assert report['partialFootprintSamples'] == 1 and report['verdict'] == 'not shown either way'
    processes = {p['pid']: p for p in report['processes']}
    assert processes[1]['lifetimeMaxBytes'] == LIMIT + 5
    assert processes[2]['lifetimeMaxBytes'] == 140
    assert 'gap' in processes[4] and 'gap' in processes[5]
    assert processes[5]['lifetimeMaxBytes'] is None
    invalid = [(15, 55, pid) for pid in (1, 3, 4, 5, 6)]
    for start, end, worker in invalid + [(0, 55, 2), (15, 80, 2), (33, 37, 2)]:
        try:
            summarize(records, start, end, worker)
        except ValueError:
            continue
        raise AssertionError('accepted invalid worker or incomplete measurement')
    records[2]['p'][0]['footprintBytes'] = LIMIT - 40
    exact = summarize(records, 15, 55, 2)
    assert exact['verdict'] == 'not shown either way' and exact['verdictWithServices'] == 'not met'
    records[2]['p'][0]['footprintBytes'] += 1
    assert summarize(records, 15, 55, 2)['verdict'] == 'not met'


def main():
    if not __debug__:
        raise RuntimeError('controls require assertions')
    summary_controls()
    with tempfile.TemporaryDirectory() as directory:
        binary = build(Path(directory))
        for mode in ('child', 'grandchild', 'mapped', 'service', 'brief', 'short', 'request', 'overlap'):
            trial(Path(directory), binary, mode)


if __name__ == '__main__':
    main()
