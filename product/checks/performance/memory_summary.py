"""A concurrent sample and a lifetime high-water mark answer different questions."""

LIMIT = 8 * 1024**3
HARNESSES = {'codex': 'Codex', 'claude': 'Claude Code', 'claude-code': 'Claude Code',
             'antigravity': 'Antigravity'}
APPLICATION = ('app', 'descendant')


def verdict(peak):
    # Polling cannot rule out unobserved processes even with no failed reads.
    return 'not met' if peak > LIMIT else 'not shown either way'


def summarize(records, start, end, worker, worker_peak=None):
    header, *samples, trailer = records
    app = header['appPid']
    if not samples or not (samples[0]['t'] <= start < end <= samples[-1]['t'] <= trailer['end']):
        raise ValueError('incomplete recording of measurement span')
    if any(a['t'] > b['t'] for a, b in zip(samples, samples[1:])):
        raise ValueError('out-of-order samples')
    if worker == app or worker <= 0:
        raise ValueError('expected a separate solve process')

    peak = with_services = count = incomplete = 0
    processes = {}
    workers = set()
    harnesses = set()
    for sample in samples:
        t = sample['t']
        measured = start <= t <= end
        own = total = 0
        missing = False
        seen = set()
        for row in sample['p']:
            pid = row['pid']
            if pid in seen:
                raise ValueError('duplicate PID in sample')
            seen.add(pid)
            if (row['source'] == 'app') != (pid == app):
                raise ValueError('inconsistent application identity')
            key = (pid, row['bornUs'])
            # A process first seen after the final measurement can have
            # started inside the span. Keep its high-water mark, never charge
            # the later instantaneous footprint to an earlier sample.
            if t > end and row['bornUs'] > end * 1000:
                continue
            process = processes.setdefault(key, dict(
                pid=pid, bornUs=key[1], firstMs=t, lifetimeMaxBytes=None,
                unreadableSamples=0, inSpanSamples=0))
            process.update(name=row['name'], source=row['source'], lastMs=t)
            high = row['lifetimeMaxBytes']
            value = row['footprintBytes']
            if any(v is not None and (type(v) is not int or v < 0) for v in (value, high)):
                raise ValueError('invalid physical footprint')
            if high:
                process['lifetimeMaxBytes'] = max(process['lifetimeMaxBytes'] or 0, high)
                process['lastCounterMs'] = t
            if not measured:
                continue
            process['inSpanSamples'] += 1
            if not high or value is None:
                process['unreadableSamples'] += 1
            if row['source'] == 'app' and not value:
                raise ValueError('unreadable application sample')
            if row['source'] in APPLICATION:
                harness = HARNESSES.get(row['name'].lower())
                if harness:
                    harnesses.add(harness)
            if value is None:
                missing = True
                continue
            if row['source'] in APPLICATION:
                own += value
                if pid == worker and row['sameExecutable'] and value:
                    workers.add(key)
            total += value
        if measured:
            if app not in seen or not own:
                raise ValueError('missing application sample')
            peak = max(peak, own)
            with_services = max(with_services, total)
            count += 1
            incomplete += missing

    if len(workers) != 1:
        raise ValueError('no unique measured solve worker among application descendants')
    if worker_peak is not None:
        if worker_peak <= 0:
            raise ValueError('invalid worker high-water mark')
        process = processes[next(iter(workers))]
        process['reportedWorkerPeakBytes'] = worker_peak
        process['lifetimeMaxBytes'] = max(worker_peak, process['lifetimeMaxBytes'] or 0)

    # A last pre-request sighting alone does not tell us whether the process
    # survived until the request. Include such ambiguity for one census gap.
    before = max(s['t'] for s in samples if s['t'] <= start)
    overlapping = [p for p in processes.values() if p['lastMs'] >= before]
    for process in overlapping:
        if not process['inSpanSamples']:
            process['gap'] = 'not sampled in span, possible boundary overlap'
        elif process.get('lastCounterMs', 0) < end:
            process['gap'] = 'no counter through end, possible unobserved exit peak'
        if process['lifetimeMaxBytes'] is None:
            process['gap'] = 'lifetime maximum unavailable'

    return dict(
        startMs=start, endMs=end, workerPid=worker, samples=count, intervalMs=header['intervalMs'],
        peakBytes=peak, peakWithServicesBytes=with_services, limitBytes=LIMIT,
        verdict=verdict(peak), verdictWithServices=verdict(with_services),
        observedHarnesses=sorted(harnesses), processes=overlapping,
        partialFootprintSamples=incomplete,
        observedLifetimeMaxSumBytes=sum(p['lifetimeMaxBytes'] or 0 for p in overlapping
                                        if p['source'] in APPLICATION),
        observedWithServicesLifetimeMaxSumBytes=sum(p['lifetimeMaxBytes'] or 0 for p in overlapping),
        everyProcessObserved=False, lifetimeMaxSumBytes=None, upperBoundBytes=None,
        observationGap='Polling can miss short lives, reparenting and final peaks between reads. '
                       'New WebKit candidates may include other clients. The observed sum is not a bound.')
