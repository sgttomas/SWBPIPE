/// The price of one requested allocation of `size` bytes:
/// max(16, next_power_of_two(size)), 0 for 0, `None` when the next power of
/// two overflows (the caller refuses the input). For s > 8 it is < 2s.
///
/// What it covers, for a requested size s >= 1:
/// - A fresh allocation's usable size. The system allocator rounds a fresh
///   request to at most the next power of two and never below 16 bytes. On
///   macOS 26 xzone malloc, requests up to 32 KiB come from fixed size classes
///   (measured: 257 -> 320, 728 -> 768, 1008 -> 1024, 4097 -> 5120,
///   16385 -> 20480) and larger requests are page-granular (16 KiB pages:
///   32769 -> 49152, 131073 -> 147456); the legacy libmalloc tiny/small/large
///   classes satisfy it too. Checked by
///   `allocation_envelope_covers_this_hosts_malloc_size`.
/// - The pages any allocation can make resident. A size-class block (s <= 32
///   KiB here) never exceeds its class, whether fresh or reused. A
///   page-granular block is page-aligned, so the program touching its s
///   requested bytes (a reallocation copies at most that many) makes at most
///   round_up(s, P) bytes resident, P = 16 KiB. For every s >= P,
///   round_up(s, P) <= envelope(s): the envelope is a power of two not below
///   max(s, P), hence a multiple of P that is not below s, and round_up(s, P)
///   is the least such multiple. (A 4 KiB page only tightens this. For s < P
///   the inequality can fail, e.g. s = 100, but those requests are served from
///   size classes.) Checked by
///   `envelope_covers_the_resident_pages_of_page_granular_blocks`.
///
/// Not covered: `malloc_size` of a reused block. A page-granular request may
/// be served from an already-held cached free block larger than its envelope
/// (observed: a `Vec` reallocation to 4 MiB returned a 7,847,936 B block
/// after a ~7.8 MB buffer was freed). That slack is memory the process
/// already held, not new demand; only the touched pages above become
/// resident. The ingress bound therefore prices requested sizes, not
/// `malloc_size`.
pub fn allocation_envelope(size: u64) -> Option<u64> {
    match size {
        0 => Some(0),
        _ => size.checked_next_power_of_two().map(|p| p.max(16)),
    }
}

#[cfg(any(test, feature = "measure-ingress"))]
pub mod counting {
    //! Per-thread allocation accounting for the ingress bound tests and the
    //! feature-gated native-smoke reader probe: the live
    //! requested bytes and the live bytes priced by `allocation_envelope` of
    //! each requested size. A moving or in-place reallocation counts its old
    //! and new sizes as live together at that instant. Only requested sizes
    //! are counted, so the measure is deterministic: it does not depend on the
    //! heap's history (which blocks the allocator reuses) or on other threads.
    use std::cell::Cell;
    use serde::Serialize;

    ::std::thread_local! {
        static ACTIVE: Cell<bool> = const { Cell::new(false) };
        static LIVE: Cell<i64> = const { Cell::new(0) };
        static PEAK: Cell<i64> = const { Cell::new(0) };
        static LIVE_PRICED: Cell<i64> = const { Cell::new(0) };
        static PEAK_PRICED: Cell<i64> = const { Cell::new(0) };
        static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
        static PHASE_PEAK: Cell<i64> = const { Cell::new(0) };
    }

    fn price(size: usize) -> i64 {
        super::allocation_envelope(size as u64).unwrap_or(u64::MAX) as i64
    }

    fn active() -> bool {
        ACTIVE.try_with(Cell::get).unwrap_or_default()
    }

    // Why: A reallocation can hold the old and new blocks simultaneously.
    fn bump(live: &'static std::thread::LocalKey<Cell<i64>>, peak: &'static std::thread::LocalKey<Cell<i64>>, added: i64, removed: i64) {
        live.with(|live| {
            live.set(live.get() + added);
            peak.with(|peak| peak.set(peak.get().max(live.get())));
            live.set(live.get() - removed);
        });
    }

    pub(crate) fn record(added: usize, removed: usize, counts_as_allocation: bool) {
        if !active() {
            return;
        }
        if counts_as_allocation {
            // Why: A counter must never unwind through the global allocator.
            ALLOCATIONS.with(|c| c.set(c.get().saturating_add(1)));
        }
        let before = LIVE.with(Cell::get);
        PHASE_PEAK.with(|peak| peak.set(peak.get().max(before + added as i64)));
        bump(&LIVE, &PEAK, added as i64, removed as i64);
        bump(&LIVE_PRICED, &PEAK_PRICED, price(added), price(removed));
    }

    #[derive(Debug, Default, Clone, Copy, Serialize)]
    pub struct Measured {
        pub peak_requested: u64,
        /// Peak of the live sum of `allocation_envelope(requested size)`.
        pub peak_priced: u64,
        pub allocations: u64,
        pub live_requested: i64,
        pub live_priced: i64,
    }

    /// The live priced bytes now (inside [`measure`]).
    pub fn live_priced() -> i64 {
        LIVE_PRICED.with(Cell::get)
    }

    /// The live requested bytes now and their peak since the last mark (or
    /// since [`measure`] began); the next phase starts from the live bytes
    /// (tests: `stored_read::phase_probe`).
    #[cfg(test)]
    pub fn phase_mark() -> (i64, i64) {
        let live = LIVE.with(Cell::get);
        let peak = PHASE_PEAK.with(|peak| peak.replace(live)).max(live);
        (live, peak)
    }

    #[cfg(test)]
    #[test]
    fn accounting_disarms_during_unwind() {
        crate::allocation_trial::run("ingress::counting::accounting_disarms_during_unwind", trial_accounting_disarms_during_unwind);
    }

    #[cfg(test)]
    fn trial_accounting_disarms_during_unwind() {
        let result = std::panic::catch_unwind(|| measure(|| panic!("fixture unwind")));
        assert!(result.is_err());
        assert!(!ACTIVE.with(Cell::get));
    }

    /// Runs `f` with this thread's accounting active from zero.
    pub fn measure<T>(f: impl FnOnce() -> T) -> (T, Measured) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) { ACTIVE.with(|a| a.set(false)); }
        }
        assert!(!ACTIVE.with(Cell::get), "allocation measures cannot nest");
        let reset = Reset;
        for cell in [&LIVE, &PEAK, &LIVE_PRICED, &PEAK_PRICED, &PHASE_PEAK] {
            cell.with(|c| c.set(0));
        }
        ALLOCATIONS.with(|c| c.set(0));
        ACTIVE.with(|a| a.set(true));
        let out = f();
        drop(reset);
        let measured = Measured {
            peak_requested: PEAK.with(Cell::get).max(0) as u64,
            peak_priced: PEAK_PRICED.with(Cell::get).max(0) as u64,
            allocations: ALLOCATIONS.with(Cell::get),
            live_requested: LIVE.with(Cell::get),
            live_priced: LIVE_PRICED.with(Cell::get),
        };
        (out, measured)
    }
}

#[test]
fn thread_measurement_records_overlapping_sizes_zero_costs_and_phase_boundaries() {
    crate::allocation_trial::run("ingress::thread_measurement_records_overlapping_sizes_zero_costs_and_phase_boundaries", trial_thread_measurement_records_overlapping_sizes_zero_costs_and_phase_boundaries);
}

#[cfg(test)]
fn trial_thread_measurement_records_overlapping_sizes_zero_costs_and_phase_boundaries() {
    let (phases, seen) = counting::measure(|| {
        counting::record(21,0,true);
        let initial=(counting::phase_mark(),counting::live_priced());
        counting::record(65,21,true);
        let replacement=(counting::phase_mark(),counting::live_priced());
        counting::record(0,65,false);
        let cleared=(counting::phase_mark(),counting::live_priced());
        (initial,replacement,cleared)
    });
    assert_eq!(phases,(((21,21),32),((65,86),128),((0,65),0)));
    assert_eq!(seen.allocations,2);
    assert_eq!(seen.peak_requested,86);
    assert_eq!(seen.peak_priced,160);
    assert_eq!(seen.live_requested,0);
    assert_eq!(seen.live_priced,0);
    let (_, empty)=counting::measure(|| ());
    assert_eq!(empty.allocations,0);
    assert_eq!(empty.peak_requested,0);
    assert_eq!(empty.peak_priced,0);
}
