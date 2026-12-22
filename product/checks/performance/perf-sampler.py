#!/usr/bin/env python3
"""Memory sampler of one desktop perf run (P-56, perf.mjs), macOS, standard library.

Take --baseline before launch. Then --app-pid PID --baseline JSON --out FILE
polls from launch until SIGTERM or exit. --summarize FILE --start MS --end MS
--worker PID uses the inclusive request-to-last-measurement span, in epoch ms.
"""
import argparse
import ctypes
import json
import os
import signal
import time

from memory_summary import summarize

RUSAGE_INFO_V4 = 4
# rusage_info_v4: a 16-byte uuid, then uint64 fields; indices below count uint64 words from the start.
RESIDENT, FOOTPRINT, LIFETIME_MAX = 2 + 6, 2 + 7, 2 + 28
PROC_PIDTBSDINFO = 3
libproc = ctypes.CDLL('/usr/lib/libproc.dylib', use_errno=True)
responsible = ctypes.CDLL(None).responsibility_get_pid_responsible_for_pid


def all_pids():
    count = libproc.proc_listallpids(None, 0)
    if count <= 0:
        raise OSError('cannot size process census')
    buffer = (ctypes.c_int * (count + 256))()
    count = libproc.proc_listallpids(buffer, ctypes.sizeof(buffer))
    if count <= 0 or count >= len(buffer):
        raise OSError('incomplete process census')
    return [buffer[i] for i in range(count) if buffer[i] > 0]


def pid_path(pid):
    buffer = ctypes.create_string_buffer(4096)
    length = libproc.proc_pidpath(pid, buffer, ctypes.sizeof(buffer))
    return buffer.value[:length].decode('utf-8', 'replace') if length > 0 else None


def rusage(pid):
    info = (ctypes.c_uint64 * 64)()
    if libproc.proc_pid_rusage(pid, RUSAGE_INFO_V4, ctypes.byref(info)) != 0:
        return None
    return info[RESIDENT], info[FOOTPRINT], info[LIFETIME_MAX]


def identity(pid):
    # Darwin proc_bsdinfo has 120 bytes through pbi_nice, then two uint64
    # start-time fields. Keep the birth time to distinguish recycled PIDs.
    info = (ctypes.c_uint64 * 17)()
    size = ctypes.sizeof(info)
    if libproc.proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, info, size) != size:
        return None
    ppid = ctypes.cast(info, ctypes.POINTER(ctypes.c_uint32))[4]
    return ppid, info[15] * 1_000_000 + info[16]


class Census:
    def __init__(self, app_pid, baseline):
        self.app = app_pid
        self.baseline = set(baseline)
        self.previous = {}
        self.root = identity(app_pid)
        path = pid_path(app_pid)
        if not self.root or not path or app_pid in self.baseline:
            raise ValueError('expected a readable, newly launched application')
        self.path = path
        self.owner = responsible(app_pid)
        directory = os.path.dirname(path)
        self.xpc = os.path.dirname(directory) + '/XPCServices/' if directory.endswith('/MacOS') else None

    def sample(self):
        pids = set(all_pids())
        self.baseline.intersection_update(pids)
        current = {}
        for pid in pids - self.baseline:
            found = identity(pid)
            if not found:
                continue
            ppid, born = found
            path = pid_path(pid) or ''
            name = os.path.basename(path)
            prior = self.previous.get(pid)
            owner = responsible(pid)
            if pid == self.app and born == self.root[1]:
                source = 'app'
            elif self.xpc and path.startswith(self.xpc):
                source = 'bundled XPC'
            elif owner == self.app:
                source = 'responsibility'
            elif name.startswith('com.apple.WebKit.') and (owner == self.owner or owner <= 0):
                # A direct launch can inherit the runner's responsibility ID.
                # As in P-56, keep new WebKit candidates apart from descendants.
                source = 'new WebKit candidate'
            else:
                source = None
            if prior and prior['bornUs'] == born:
                name = name or prior['name']
                if not source or prior['source'] == 'descendant':
                    source = prior['source']  # retain even after the parent exits
            current[pid] = dict(pid=pid, ppid=ppid, bornUs=born, name=name,
                                source=source, sameExecutable=path == self.path)

        # Resolve the entire tree in this census, independent of PID order.
        # Direct ancestry takes precedence over inherited XPC responsibility.
        changed = True
        while changed:
            changed = False
            for row in current.values():
                parent = current.get(row['ppid'])
                if not parent or not parent['source'] or row['source'] in ('app', 'descendant'):
                    continue
                if parent['source'] in ('app', 'descendant'):
                    row['source'] = 'descendant'
                    changed = True
                elif not row['source']:
                    row['source'] = 'service descendant'
                    changed = True

        self.previous = {pid: row for pid, row in current.items() if row['source']}
        rows = list(self.previous.values())
        for row in rows:
            pid = row['pid']
            usage = rusage(pid)
            after = identity(pid)
            if after and after[1] != row['bornUs']:
                usage = None
            row['rssBytes'], row['footprintBytes'], row['lifetimeMaxBytes'] = usage or (None, None, None)
        return rows


def capture(args):
    census = Census(args.app_pid, json.loads(args.baseline))
    stop = []
    signal.signal(signal.SIGTERM, lambda *_: stop.append(True))
    gone = 0
    with open(args.out, 'x', encoding='utf-8', buffering=1) as evidence:
        def emit(value):
            evidence.write(json.dumps(value, separators=(',', ':')) + '\n')

        emit(dict(appPid=args.app_pid, intervalMs=args.interval_ms))
        while True:
            # Take one final census on stop to bracket the last measurement.
            final = bool(stop)
            started = time.monotonic()
            before = time.time_ns() // 1_000_000
            rows = census.sample()
            emit(dict(fromMs=before, t=time.time_ns() // 1_000_000, p=rows))
            alive = any(row['source'] == 'app' and row['footprintBytes'] for row in rows)
            gone = 0 if alive else gone + 1
            if gone >= 2 or final:
                break
            time.sleep(max(0.0, args.interval_ms / 1000 - (time.monotonic() - started)))
        emit(dict(end=time.time_ns() // 1_000_000))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--app-pid', type=int)
    parser.add_argument('--baseline', nargs='?', const='list')
    parser.add_argument('--interval-ms', type=int, default=20)
    parser.add_argument('--out')
    parser.add_argument('--summarize')
    parser.add_argument('--start', type=float)
    parser.add_argument('--end', type=float)
    parser.add_argument('--worker', type=int)
    parser.add_argument('--worker-peak', type=int)
    args = parser.parse_args(argv)
    if args.summarize:
        if None in (args.start, args.end, args.worker):
            parser.error('summary requires --start, --end and --worker')
        with open(args.summarize, encoding='utf-8') as evidence:
            report = summarize([json.loads(line) for line in evidence],
                               args.start, args.end, args.worker, args.worker_peak)
        print(json.dumps(report))
    elif args.baseline == 'list':
        print(json.dumps(all_pids(), separators=(',', ':')))
    elif args.app_pid and args.out and args.baseline and args.interval_ms > 0:
        capture(args)
    else:
        parser.error('sampling requires --app-pid, --baseline JSON, --out and a positive interval')


if __name__ == '__main__':
    main()
