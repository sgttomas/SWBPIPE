extern crate self as open_pipe_stress_frame_kernel;
pub mod exact_sum;
mod pressure_sum;
use pressure_sum::SumError;

fn check(values: impl IntoIterator<Item = f64>, expected: Result<f64, SumError>) {
    let result = pressure_sum::exact_sum(values).map(f64::to_bits);
    assert_eq!(result, expected.map(f64::to_bits), "pressure result");
    println!("{result:?}");
}

fn main() {
    use SumError::{NonFinite, NonRepresentable};
    let tiny = f64::from_bits(1);
    let half = 2.0_f64.powi(-53);
    let max = f64::MAX;
    check([], Ok(0.0));
    check([-0.0, 0.0], Ok(0.0));
    check([tiny, tiny], Ok(f64::from_bits(2)));
    check([1.0, half], Ok(1.0));
    check([1.0, half, tiny], Ok(1.0 + f64::EPSILON));
    check([max, max, -max], Ok(max));
    check([max, tiny, -max], Ok(tiny));
    check([max, -max], Ok(0.0));
    check([f64::from_bits(0x7ff8000000000042), 1.0], Err(NonFinite));
    check([1.0, f64::NEG_INFINITY, 3.0], Err(NonFinite));
    check([max, max], Err(NonRepresentable));
    let values = [-tiny, -max, 1.0];
    let max_rhs = tiny;
    check(values.iter().map(|v| v.abs() / max_rhs), Err(NonFinite));
    #[cfg(inject)]
    check([1.0, 2.0, 3.0], Err(SumError::AccumulatorOverflow));
}
