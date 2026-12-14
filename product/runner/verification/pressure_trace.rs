use exact_sum::{event, events};

struct Observed<I>(I);
struct Polls<I>(I);

impl<I: IntoIterator<Item = f64>> IntoIterator for Observed<I> {
    type Item = f64;
    type IntoIter = Polls<I::IntoIter>;

    fn into_iter(self) -> Self::IntoIter {
        event("acquire", 0);
        Polls(self.0.into_iter())
    }
}

impl<I: Iterator<Item = f64>> Iterator for Polls<I> {
    type Item = f64;

    fn next(&mut self) -> Option<Self::Item> {
        let value = self.0.next();
        match value {
            Some(v) => event("poll", v.to_bits()),
            None => event("end", 0),
        }
        value
    }
}

impl<I> Drop for Polls<I> {
    fn drop(&mut self) {
        event("drop", 0);
    }
}

#[track_caller]
pub(crate) fn exact_sum<I: IntoIterator<Item = f64>>(values: I) -> Result<f64, SumError> {
    let caller = std::panic::Location::caller();
    let file = caller.file().rsplit('/').next().unwrap();
    let chain = std::any::type_name::<I>().contains("Chain<");
    events();
    let result = observed_sum(Observed(values));
    let trace = events();
    let mut expected = vec![("new", 0), ("acquire", 0)];
    for &(op, bits) in &trace {
        if op == "poll" {
            expected.extend([("poll", bits), ("add", bits)]);
        }
    }
    match result {
        Err(SumError::NonFinite | SumError::AccumulatorOverflow) => expected.push(("drop", 0)),
        _ => expected.extend([("end", 0), ("drop", 0), ("round", 0)]),
    }
    assert_eq!(trace, expected, "pressure order at {caller}");
    eprintln!(
        "PRESSURE {file}:{} chain={chain} {:?} {trace:?}",
        caller.line(),
        result.map(f64::to_bits)
    );
    result
}
