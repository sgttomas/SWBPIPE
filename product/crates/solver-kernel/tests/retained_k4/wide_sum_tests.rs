//! K4 tests of `retained/wide_sum.rs` (the brief's B) and the N5 streams of
//! K3's arithmetic at K4's working precisions (the brief's D).
use super::super::wide::multi::{SupportedWidth, WideContext};
use super::super::wide::Wide;
use super::*;
use std::time::Instant;

#[allow(dead_code)]
#[path = "support.rs"]
mod support;
use support::*;

const TARGETED: &str = include_str!("sum_targeted.txt");
const DIFF_MANIFEST: &str = include_str!("sum_differential.txt");
const DIFF_SAMPLE: &str = include_str!("sum_differential_sample.txt");
const STREAMS: &str = include_str!("streams.txt");
const STREAMS_SAMPLE: &str = include_str!("streams_sample.txt");
const SHA256SUMS: &str = include_str!("SHA256SUMS");

#[test]
fn committed_vectors_match_their_recorded_sha256() {
    let files: &[(&str, &str)] = &[
        ("sum_targeted.txt", TARGETED),
        ("sum_differential.txt", DIFF_MANIFEST),
        ("sum_differential_sample.txt", DIFF_SAMPLE),
        ("streams.txt", STREAMS),
        ("streams_sample.txt", STREAMS_SAMPLE),
        ("declared.txt", include_str!("declared.txt")),
        ("member_recovery.txt", include_str!("member_recovery.txt")),
        ("member_maximum.txt", include_str!("member_maximum.txt")),
        ("member_maximum_capacity.txt", include_str!("member_maximum_capacity.txt")),
        ("ledger.txt", LEDGER),
    ];
    for (name, text) in files {
        let line = SHA256SUMS
            .lines()
            .find(|l| l.ends_with(&format!("  {name}")))
            .unwrap_or_else(|| panic!("{name} not in SHA256SUMS"));
        assert_eq!(sha256_hex(text.as_bytes()), &line[..64], "{name}");
    }
}

/// Adds one vector term (`[~]w:`, `f:`, `x:`, `i:`, `s:`) to a sum.
fn add_term<const L: usize>(
    sum: &mut ExactWideSum,
    ctx: &mut WideContext<L>,
    token: &str,
) -> Result<(), SumRefusal>
where
    Wide<L>: SupportedWidth,
{
    let (negate, body) = match token.strip_prefix('~') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let (kind, value) = body.split_at(2);
    match kind {
        "w:" => sum.add_wide(&parse::<L>(value), negate),
        "f:" => sum.add_binary64(f64_bits(value), negate),
        "x:" => {
            let (a, b) = value.split_once('*').unwrap();
            sum.add_product(ctx, &parse::<L>(a), &parse::<L>(b), negate)
        }
        "i:" => {
            let negative = value.starts_with('-');
            let (hex, e) = value[1..].split_once('@').unwrap();
            sum.add_integer(negative != negate, &hex_limbs(hex), e.parse().unwrap())
        }
        "s:" => {
            let (w, rest) = value.split_once('*').unwrap();
            let (factor, pow2) = rest.split_once('@').unwrap();
            sum.add_wide_scaled(
                &parse::<L>(w),
                negate,
                factor.parse().unwrap(),
                pow2.parse().unwrap(),
            )
        }
        other => panic!("unknown term kind {other}"),
    }
}

fn run_targeted<const L: usize>(p: u32, terms: &[&str], expect: &str) -> bool
where
    Wide<L>: SupportedWidth,
{
    let mut c = ctx::<L>(p);
    let mut sum = ExactWideSum::new();
    let mut refused = None;
    for t in terms {
        if let Err(r) = add_term(&mut sum, &mut c, t) {
            refused = Some(r);
            break;
        }
    }
    let got = match refused {
        Some(r) => r,
        None => match sum.round(&mut c) {
            Ok(v) => {
                assert_eq!(tok(&v), expect, "p {p} terms {terms:?}");
                if expect == "Z+" {
                    assert!(!v.is_sign_negative(), "exact zero must be +0");
                }
                return true;
            }
            Err(r) => r,
        },
    };
    let expected = match expect {
        "refuse:span" => SumRefusal::Span,
        "refuse:exponent" => SumRefusal::Exponent,
        other => panic!("p {p} terms {terms:?}: refused {got:?}, expected {other}"),
    };
    assert_eq!(got, expected, "p {p} terms {terms:?}");
    false
}

#[test]
fn targeted_sums_match_the_fraction_oracle() {
    let mut per_width = [0usize; 3];
    let mut refusals = 0;
    let mut zeros = 0;
    for line in TARGETED.lines() {
        let (lhs, expect) = line.split_once(" = ").unwrap();
        let f: Vec<&str> = lhs.split_whitespace().collect();
        let (l, p, n) = (
            f[1],
            f[2].parse::<u32>().unwrap(),
            f[3].parse::<usize>().unwrap(),
        );
        let terms = &f[4..];
        assert_eq!(terms.len(), n);
        let ok = match l {
            "4" => {
                per_width[0] += 1;
                run_targeted::<4>(p, terms, expect)
            }
            "8" => {
                per_width[1] += 1;
                run_targeted::<8>(p, terms, expect)
            }
            "16" => {
                per_width[2] += 1;
                run_targeted::<16>(p, terms, expect)
            }
            other => panic!("width {other}"),
        };
        refusals += usize::from(!ok);
        zeros += usize::from(expect == "Z+");
    }
    assert!(per_width.iter().all(|&n| n > 50), "{per_width:?}");
    assert_eq!(refusals, 4, "span and exponent refusals");
    assert!(zeros >= 30, "{zeros}");
}

#[test]
fn rv12_counterexample_is_rounded_once_and_a_fold_misrounds_it() {
    let mut c = ctx::<4>(128);
    let one_plus = w_value::<4>(false, 0, &[1, 1 << 63]); // 1 + 2^-127
    let half = w_value::<4>(false, -128, &[1]);
    let far = w_value::<4>(true, -400, &[1]);
    let mut sum = ExactWideSum::new();
    for t in [&one_plus, &half, &far] {
        sum.add_wide(t, false).unwrap();
    }
    let once = sum.round(&mut c).unwrap();
    assert_eq!(tok(&once), tok(&one_plus));
    // The fold at p (the mutant K4-M1's arithmetic) gives 1 + 2^-126.
    let a = c.add(&one_plus, &half).unwrap();
    let folded = c.add(&a, &far).unwrap();
    assert_ne!(tok(&folded), tok(&once));
}

#[test]
fn zero_negation_absolute_value_and_reuse() {
    let mut c = ctx::<8>(320);
    let mut sum = ExactWideSum::new();
    let x = lift::<8>(-3.5);
    sum.add_wide(&x, false).unwrap();
    sum.add_binary64(3.5, false).unwrap();
    assert!(sum.is_zero().unwrap());
    let z = sum.round(&mut c).unwrap();
    assert!(z.is_zero() && !z.is_sign_negative());
    sum.clear();
    let empty = sum.round(&mut c).unwrap();
    assert!(empty.is_zero() && !empty.is_sign_negative());
    sum.add_binary64(-2.0, false).unwrap();
    assert_eq!(sum.signum().unwrap(), -1);
    sum.make_absolute().unwrap();
    assert_eq!(tok(&sum.round(&mut c).unwrap()), tok(&lift::<8>(2.0)));
    sum.negate();
    assert_eq!(tok(&sum.round(&mut c).unwrap()), tok(&lift::<8>(-2.0)));
    // add_scaled: 3·2^5·(−2) + 192 = 0 exactly.
    let mut other = ExactWideSum::new();
    other.add_scaled(&sum, false, 3, 5).unwrap();
    other.add_binary64(192.0, false).unwrap();
    assert!(other.is_zero().unwrap());
    // Work is charged (term limbs, nettings, the from_integer length).
    let w = sum.work();
    assert!(w.term_limbs > 0 && w.net_limbs > 0 && w.rounded_limbs > 0);
    assert_eq!(
        w.checked_lme().exact().unwrap(),
        w.term_limbs + w.shift_limbs + w.net_limbs + w.rounded_limbs
    );
}

#[test]
fn a_refused_span_adds_nothing() {
    let mut c = ctx::<4>(128);
    let mut sum = ExactWideSum::new();
    sum.add_binary64(1.0, false).unwrap();
    let far = w_value::<4>(false, -8128, &[1]);
    assert_eq!(sum.add_wide(&far, false), Err(SumRefusal::Span));
    // The value is unchanged by the refused term.
    assert_eq!(tok(&sum.round(&mut c).unwrap()), tok(&lift::<4>(1.0)));
    let near = w_value::<4>(false, -8127, &[1]);
    sum.add_wide(&near, false).unwrap();
    assert_eq!(sum.work().max_span_bits, 8128);
}

// ---------------------------------------------------------------- the differential

/// The generator's `rand_mantissa`, call for call (little-endian limbs).
fn rand_mantissa(rng: &mut SplitMix64, p: usize) -> Vec<u64> {
    let l = p.div_ceil(64);
    let mut m = shr(&rand_bits(rng, l), 64 * l - p);
    set_bit(&mut m, p - 1);
    let sel = rng.next();
    match sel % 6 {
        0 => {
            let nb = 1 + (sel >> 8) as usize % p;
            clear_below(&mut m, p - nb);
        }
        1 => {
            m = vec![0; l];
            for i in 0..p {
                set_bit(&mut m, i);
            }
        }
        2 => {
            m = vec![0; l];
            set_bit(&mut m, p - 1);
            set_bit(&mut m, (sel >> 8) as usize % (p - 1));
        }
        _ => {}
    }
    m
}

enum Term<const L: usize>
where
    Wide<L>: SupportedWidth,
{
    Value(Wide<L>, bool),
    Binary64(u64, bool),
    Product(Wide<L>, Wide<L>, bool),
    Integer(bool, Vec<u64>, i64, bool),
}

impl<const L: usize> Term<L>
where
    Wide<L>: SupportedWidth,
{
    fn negated(&self) -> Self {
        match self {
            Self::Value(w, n) => Self::Value(*w, !n),
            Self::Binary64(b, n) => Self::Binary64(*b, !n),
            Self::Product(a, b, n) => Self::Product(*a, *b, !n),
            Self::Integer(s, m, e, n) => Self::Integer(*s, m.clone(), *e, !n),
        }
    }

    fn token(&self) -> String {
        let (neg, body) = match self {
            Self::Value(w, n) => (*n, format!("w:{}", tok(w))),
            Self::Binary64(b, n) => (*n, format!("f:{b:016x}")),
            Self::Product(a, b, n) => (*n, format!("x:{}*{}", tok(a), tok(b))),
            Self::Integer(s, m, e, n) => {
                let mut hex = String::new();
                let top = m.iter().rposition(|&l| l != 0).unwrap_or(0);
                hex.push_str(&format!("{:x}", m[top]));
                for k in (0..top).rev() {
                    hex.push_str(&format!("{:016x}", m[k]));
                }
                (*n, format!("i:{}{hex}@{e}", if *s { '-' } else { '+' }))
            }
        };
        format!("{}{body}", if neg { "~" } else { "" })
    }

    fn add(&self, sum: &mut ExactWideSum, c: &mut WideContext<L>) -> Result<(), SumRefusal> {
        match self {
            Self::Value(w, n) => sum.add_wide(w, *n),
            Self::Binary64(b, n) => sum.add_binary64(f64::from_bits(*b), *n),
            Self::Product(a, b, n) => sum.add_product(c, a, b, *n),
            Self::Integer(s, m, e, n) => sum.add_integer(*s != *n, m, *e),
        }
    }
}

/// The generator's `gen_sum`, call for call.
fn gen_sum<const L: usize>(rng: &mut SplitMix64, p: usize) -> Vec<Term<L>>
where
    Wide<L>: SupportedWidth,
{
    let r = rng.next();
    let n = 2 + r % 63;
    let base = ((r >> 8) % 801) as i64 - 400;
    let mut terms: Vec<Term<L>> = Vec::new();
    for _ in 0..n {
        let s = rng.next();
        let kind = s % 8;
        let neg = (s >> 3) & 1 == 1;
        if kind == 4 && !terms.is_empty() {
            let k = ((s >> 4) % terms.len() as u64) as usize;
            let copy = terms[k].negated();
            terms.push(copy);
            continue;
        }
        if kind <= 4 {
            let mut e = base + ((s >> 4) % 257) as i64 - 128;
            if (s >> 16) % 16 == 0 {
                e = base + ((s >> 20) % 4001) as i64 - 2000;
            }
            let m = rand_mantissa(rng, p);
            terms.push(Term::Value(w_value::<L>(neg, e, &m), false));
        } else if kind == 5 {
            let biased = (base + 1023 + ((s >> 4) % 101) as i64 - 50).clamp(1, 2046) as u64;
            let frac = rng.next() & ((1u64 << 52) - 1);
            let bits = (u64::from(neg) << 63) | (biased << 52) | frac;
            terms.push(Term::Binary64(bits, false));
        } else if kind == 6 {
            let ea = base.div_euclid(2) + ((s >> 4) % 101) as i64 - 50;
            let eb = base - base.div_euclid(2) + ((s >> 12) % 101) as i64 - 50;
            let a = w_value::<L>(neg, ea, &rand_mantissa(rng, p));
            let b = w_value::<L>(false, eb, &rand_mantissa(rng, p));
            terms.push(Term::Product(a, b, false));
        } else {
            let limbs = 1 + ((s >> 4) % 8) as usize;
            let mut mag = rand_bits(rng, limbs);
            mag[0] |= 1;
            let e = base - 64 * limbs as i64 + ((s >> 12) % 129) as i64 - 64;
            terms.push(Term::Integer(neg, mag, e, false));
        }
    }
    terms
}

fn run_sum_differential<const L: usize>(name: &str, p: u32)
where
    Wide<L>: SupportedWidth,
{
    let started = Instant::now();
    let (seed, count, chunk_len, sha, chunks) = manifest_stream(DIFF_MANIFEST, "stream", name);
    assert!(count >= 100_000, "{name}: {count}");
    let samples: Vec<&str> = DIFF_SAMPLE
        .lines()
        .filter(|l| l.split_whitespace().next() == Some(name))
        .collect();
    assert_eq!(samples.len(), 1000, "{name}");
    let mut rng = SplitMix64(seed);
    let mut c = ctx::<L>(p);
    let mut sum = ExactWideSum::new();
    let mut total = Sha256::new();
    let mut chunk = Sha256::new();
    let mut record = Vec::new();
    let mut term_count = 0usize;
    for i in 0..count {
        let terms = gen_sum::<L>(&mut rng, p as usize);
        term_count += terms.len();
        sum.clear();
        for t in &terms {
            t.add(&mut sum, &mut c).unwrap();
        }
        let v = sum.round(&mut c).unwrap();
        if let Some(sample) = samples.get(i) {
            let (lhs, expect) = sample.split_once(" = ").unwrap();
            let f: Vec<&str> = lhs.split_whitespace().collect();
            assert_eq!(f[1].parse::<usize>().unwrap(), i);
            let tokens: Vec<String> = terms.iter().map(|t| t.token()).collect();
            assert_eq!(
                f[2].parse::<usize>().unwrap(),
                terms.len(),
                "{name} sum {i}"
            );
            assert_eq!(
                sha256_hex(tokens.join(" ").as_bytes()),
                f[3],
                "{name} sum {i} (generator port)"
            );
            assert_eq!(tok(&v), expect, "{name} sum {i}");
        }
        record.clear();
        record.push(0);
        enc(&v, &mut record);
        total.update(&record);
        chunk.update(&record);
        if (i + 1) % chunk_len == 0 {
            let done = std::mem::replace(&mut chunk, Sha256::new());
            assert_eq!(
                done.hex(),
                chunks[i / chunk_len],
                "{name} chunk {}",
                i / chunk_len
            );
        }
    }
    assert_eq!(total.hex(), sha, "{name}");
    println!(
        "{name}: {count} sums ({term_count} terms) at p = {p}, L = {L}, debug wall time {:.1} s",
        started.elapsed().as_secs_f64()
    );
}

#[test]
fn sum_differential_p128() {
    run_sum_differential::<4>("sum128", 128);
}
#[test]
fn sum_differential_p192() {
    run_sum_differential::<4>("sum192", 192);
}
#[test]
fn sum_differential_p256() {
    run_sum_differential::<4>("sum256", 256);
}
#[test]
fn sum_differential_p320() {
    run_sum_differential::<8>("sum320", 320);
}
#[test]
fn sum_differential_p512() {
    run_sum_differential::<8>("sum512", 512);
}
#[test]
fn sum_differential_p576() {
    run_sum_differential::<16>("sum576", 576);
}
#[test]
fn sum_differential_p1024() {
    run_sum_differential::<16>("sum1024", 1024);
}

// ---------------------------------------------------------------- D: the N5 streams

fn run_stream<const L: usize>(name: &str, p: u32)
where
    Wide<L>: SupportedWidth,
{
    let started = Instant::now();
    let (seed, count, chunk_len, sha, chunks) = manifest_stream(STREAMS, "stream", name);
    assert!(count >= 1_000_000, "{name}: {count}");
    let samples: Vec<Vec<&str>> = STREAMS_SAMPLE
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .filter(|f| f[0] == name)
        .collect();
    assert_eq!(samples.len(), 1000, "{name}");
    let mut rng = SplitMix64(seed);
    let mut c = ctx::<L>(p);
    let mut total = Sha256::new();
    let mut chunk = Sha256::new();
    let mut record = Vec::new();
    let mut per_op = [0usize; 5];
    for i in 0..count {
        let (op, a, b) = k3_gen_operands::<L>(&mut rng);
        per_op[op as usize] += 1;
        let result = apply(&mut c, op, &a, &b);
        if let Some(sample) = samples.get(i) {
            assert_eq!(
                (
                    sample[2],
                    sample[3].parse::<u32>().unwrap(),
                    sample[4],
                    sample[5]
                ),
                (OP_NAMES[op as usize], p, tok(&a).as_str(), tok(&b).as_str()),
                "{name} operands {i} (generator port)"
            );
            let got = match &result {
                Ok(v) => tok(v),
                Err(_) => "E:div0".to_string(),
            };
            assert_eq!(got, sample[6], "{name} record {i}");
        }
        record.clear();
        record.push(op);
        match result {
            Ok(v) => {
                record.push(0);
                enc(&v, &mut record);
            }
            Err(super::super::wide::WideError::DivisionByZero) => {
                record.push(1);
                record.extend(std::iter::repeat_n(0u8, 9 + 8 * L));
            }
            Err(e) => panic!("{name} record {i}: unexpected {e:?}"),
        }
        total.update(&record);
        chunk.update(&record);
        if (i + 1) % chunk_len == 0 {
            let done = std::mem::replace(&mut chunk, Sha256::new());
            assert_eq!(
                done.hex(),
                chunks[i / chunk_len],
                "{name} chunk {}",
                i / chunk_len
            );
        }
    }
    assert_eq!(total.hex(), sha, "{name} stream");
    for (op, n) in per_op.iter().enumerate() {
        assert!(*n > count / 6, "{name}: {} {}", OP_NAMES[op], n);
    }
    println!(
        "{name}: {count} operations at p = {p}, L = {L}, debug wall time {:.1} s",
        started.elapsed().as_secs_f64()
    );
}

#[test]
fn n5_stream_p128_l4() {
    run_stream::<4>("p128", 128);
}
#[test]
fn n5_stream_p192_l4() {
    run_stream::<4>("p192", 192);
}
#[test]
fn n5_stream_p320_l8() {
    run_stream::<8>("p320", 320);
}
#[test]
fn n5_stream_p576_l16() {
    run_stream::<16>("p576", 576);
}

// ---------------------------------------------------------------- KF3: the reset after a refusal

#[test]
fn a_refused_term_writes_nothing_and_reset_zeroes_both_magnitudes_in_full() {
    // T3 KF3 (D1 revision 5a.3 amendment A2; ROOT's ruling 7 on I19's plan).
    let mut sum = ExactWideSum::new();
    sum.add_binary64(1.0, false).unwrap();
    let before = (sum.positive, sum.negative, sum.used, sum.anchor, sum.high);
    let work = sum.work();
    // A term 8,128 bits above 2^0 spans 8,129 bits: refused before any write.
    let far = Wide::<4>::ONE.mul_pow2(8128).unwrap();
    assert_eq!(sum.add_wide(&far, false), Err(SumRefusal::Span));
    assert_eq!(
        (sum.positive, sum.negative, sum.used, sum.anchor, sum.high),
        before
    );
    assert_eq!(sum.work(), work);
    // `clear` zeroes only the used prefix; a bit beyond it (the in-loop
    // refusal's partial write, unreachable under the span check) would stay.
    sum.positive[SUM_LIMBS - 1] = 1;
    sum.negative[SUM_LIMBS - 2] = 7;
    sum.clear();
    assert_eq!(sum.positive[SUM_LIMBS - 1], 1);
    // `reset` zeroes every limb of both magnitudes and keeps the work counts.
    sum.add_binary64(3.0, true).unwrap();
    let work = sum.work();
    sum.reset();
    assert!(sum
        .positive
        .iter()
        .chain(sum.negative.iter())
        .all(|&l| l == 0));
    assert_eq!((sum.used, sum.empty, sum.anchor, sum.high), (0, true, 0, 0));
    assert_eq!(sum.work(), work);
    // The accumulator is exact again: 2^-60 + 1 − 1 = 2^-60.
    let mut ctx = WideContext::<4>::new(128).unwrap();
    sum.add_binary64(2f64.powi(-60), false).unwrap();
    sum.add_binary64(1.0, false).unwrap();
    sum.add_binary64(1.0, true).unwrap();
    assert_eq!(
        sum.round(&mut ctx).unwrap(),
        Wide::<4>::from_f64(2f64.powi(-60)).unwrap()
    );
}

#[test]
fn checked_work_carry_reservation_poison_and_full_reset() {
    let mut sum = ExactWideSum::new();
    sum.empty = false;
    sum.used = 3;
    sum.positive[..3].fill(u64::MAX);
    sum.work.term_limbs = u64::MAX - 2;
    let result = sum.add_raw(false, &[1], 0);
    assert_eq!(result, Err(SumRefusal::WorkAccounting(WorkFault::Overflow)));
    assert_eq!(
        sum.work.term_limbs,
        u64::MAX - 2,
        "failed carry and pending base are uncharged"
    );
    assert!(sum.poisoned);
    assert_eq!(sum.positive[..3], [0, 0, u64::MAX]);
    sum.clear();
    assert!(!sum.poisoned);
    assert!(sum.positive.iter().chain(&sum.negative).all(|&x| x == 0));
    assert_eq!(
        sum.signum(),
        Err(SumRefusal::WorkAccounting(WorkFault::Overflow))
    );
}

#[test]
fn checked_work_compound_span_poison_rejects_zero_donor_shortcut() {
    let mut donor = ExactWideSum::new();
    donor.add_integer(false, &[1], 0).unwrap();
    donor.add_integer(true, &[1], -8127).unwrap();
    let mut target = ExactWideSum::new();
    target.add_integer(false, &[1], 8127).unwrap();
    assert_eq!(
        target.add_scaled(&donor, false, 1, 0),
        Err(SumRefusal::Span)
    );
    assert!(target.poisoned);
    let mut recipient = ExactWideSum::new();
    assert_eq!(
        recipient.add_scaled(&target, false, 0, 0),
        Err(SumRefusal::WorkAccounting(WorkFault::Inconsistent))
    );
    target.clear();
    assert!(!target.poisoned);
    target.add_binary64(3.0, false).unwrap();
    assert_eq!(target.signum().unwrap(), 1);
}

#[test]
fn checked_work_base_reservation_and_observation_are_transactional() {
    let mut sum = ExactWideSum::new();
    sum.work.term_limbs = u64::MAX - 1;
    assert_eq!(
        sum.add_binary64(1.0, false),
        Err(SumRefusal::WorkAccounting(WorkFault::Overflow))
    );
    assert!(sum.empty);
    assert!(!sum.poisoned);
    assert_eq!(sum.work.term_limbs, u64::MAX - 1);
    let mut observed = ExactWideSum::new();
    observed.add_binary64(1.0, false).unwrap();
    observed.work.net_limbs = u64::MAX - observed.work.term_limbs;
    assert_eq!(
        observed.signum(),
        Err(SumRefusal::WorkAccounting(WorkFault::Overflow))
    );
    assert_eq!(observed.work.net_limbs, u64::MAX - observed.work.term_limbs);
}

#[test]
fn checked_work_persistent_clone_delta_preserves_later_loss() {
    let mut source = ExactWideSum::new();
    source.add_binary64(1.0, false).unwrap();
    source.test_seed_term_work(u64::MAX - 7);
    let mut clone = CloneWork::new(&source);
    let (sign, first) = clone.signum();
    assert_eq!(sign.unwrap(), 1);
    assert_eq!(first.checked_lme().exact(), Ok(2));
    let mut ctx = WideContext::<16>::new(1024).unwrap();
    let (rounded, later) = clone.round(&mut ctx);
    assert_eq!(
        rounded,
        Err(SumRefusal::WorkAccounting(WorkFault::Overflow))
    );
    assert_eq!(later.checked_lme().exact(), Err(WorkFault::Overflow));
    assert_eq!(later.net_limbs, 4, "only the committed netting delta");
    assert_eq!(
        later.rounded_limbs, 0,
        "failed prospective round stays uncharged"
    );
    assert_eq!(source.work().checked_lme().exact(), Ok(u64::MAX - 7));
    assert_eq!(ctx.work().checked_lme(16).exact(), Ok(0));
}

// ---- R-1: route-independent checks of the kept arithmetic, from the deleted K4 test modules.
// The retained kernel method's modules left the build (R-1); these tests exercised only code that
// stays (`exact_sum::ExactAccumulator`, this module's `ExactWideSum` and `CloneWork`, and
// `wide::multi::WideContext`), so they move here unchanged from `ledger_tests.rs`,
// `adaptive_tests.rs`, `bound_tests.rs` and `publication_tests.rs`.

// From ledger_tests.rs: the `exact_sum.rs` accessor against the generator's ledger vectors.
use crate::exact_sum::ExactAccumulator;
use super::super::wide::multi::Binary64Outcome;

const LEDGER: &str = include_str!("ledger.txt");

struct Row {
    values: Vec<f64>,
    net: (bool, Vec<u64>, i64),
    rounded: Vec<(u32, String)>,
    round: Option<u64>,
}

fn rows() -> Vec<Row> {
    LEDGER
        .lines()
        .map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let n: usize = f[1].parse().unwrap();
            let values = f[2..2 + n].iter().map(|h| f64_bits(h)).collect();
            let mut k = 2 + n;
            assert_eq!(f[k], "net");
            let net_tok = f[k + 1];
            let negative = net_tok.starts_with('-');
            let (hex, e) = net_tok[1..].split_once('@').unwrap();
            let mut mag = hex_limbs(hex);
            while mag.len() > 1 && mag.last() == Some(&0) {
                mag.pop();
            }
            if mag == [0] {
                mag.clear();
            }
            k += 2;
            let mut rounded = Vec::new();
            while f[k] != "round" {
                rounded.push((f[k][1..].parse().unwrap(), f[k + 1].to_string()));
                k += 2;
            }
            let round = match f[k + 1] {
                "R" => None,
                h => Some(u64::from_str_radix(h, 16).unwrap()),
            };
            Row {
                values,
                net: (negative, mag, e.parse().unwrap()),
                rounded,
                round,
            }
        })
        .collect()
}

fn accumulate(values: &[f64]) -> ExactAccumulator {
    let mut acc = ExactAccumulator::new();
    for &v in values {
        acc.add(v).unwrap();
    }
    acc
}

/// The accessor's (negative, magnitude at 2^-2148) in canonical odd form.
fn canonical(negative: bool, magnitude: &[u64], exponent: i64) -> (bool, Vec<u64>, i64) {
    let Some(low) = magnitude.iter().position(|&l| l != 0) else {
        return (false, Vec::new(), 0);
    };
    let shift = low * 64 + magnitude[low].trailing_zeros() as usize;
    let mut out = shr(magnitude, shift);
    while out.last() == Some(&0) {
        out.pop();
    }
    (negative, out, exponent + shift as i64)
}

fn rounded_at<const L: usize>(p: u32, negative: bool, magnitude: &[u64], exponent: i64) -> String
where
    Wide<L>: SupportedWidth,
{
    tok(&ctx::<L>(p)
        .from_integer(negative, magnitude, exponent)
        .unwrap())
}

#[test]
fn the_accessor_nets_once_with_the_quantum_and_a_zero_is_plus_zero() {
    let rows = rows();
    assert!(rows.len() > 400);
    let mut cancelled = 0;
    for row in &rows {
        let acc = accumulate(&row.values);
        let (negative, magnitude, exponent) = acc.net_parts();
        assert_eq!(exponent, -2148, "the 2^-2148 quantum");
        assert_eq!(magnitude.len(), 68);
        let got = canonical(negative, &magnitude, exponent);
        assert_eq!(got, row.net, "{:?}", row.values);
        if magnitude.iter().all(|&l| l == 0) {
            assert!(!negative, "a zero is (+, 0)");
            cancelled += 1;
        }
        // Netting agrees with the accumulator's own sign.
        assert_eq!(
            acc.signum(),
            if magnitude.iter().all(|&l| l == 0) {
                0
            } else if negative {
                -1
            } else {
                1
            }
        );
    }
    assert!(cancelled >= 3, "{cancelled}");
}

#[test]
fn the_projection_matches_the_fraction_oracle_at_every_precision() {
    for row in rows() {
        let (negative, magnitude, exponent) = accumulate(&row.values).net_parts();
        for (p, expect) in &row.rounded {
            let got = match *p {
                53 | 128 | 192 | 256 => rounded_at::<4>(*p, negative, &magnitude, exponent),
                320 | 512 => rounded_at::<8>(*p, negative, &magnitude, exponent),
                _ => rounded_at::<16>(*p, negative, &magnitude, exponent),
            };
            assert_eq!(&got, expect, "p {p} {:?}", row.values);
        }
    }
}

#[test]
fn the_projection_at_p53_gives_round_on_normal_results_and_the_exact_projection_everywhere() {
    let mut normal = 0;
    let mut exact_checked = 0;
    for row in rows() {
        let acc = accumulate(&row.values);
        let (negative, magnitude, exponent) = acc.net_parts();
        let rounded = acc.round();
        // p = 53: wherever round() is a normal binary64 (or zero), the bits agree.
        let at53 = ctx::<4>(53)
            .from_integer(negative, &magnitude, exponent)
            .unwrap();
        if let Ok(r) = rounded {
            if r == 0.0 || r.is_normal() {
                let v = at53.to_binary64();
                match v {
                    Binary64Outcome::Normal(x) => {
                        assert_eq!(x.to_bits(), r.to_bits(), "{:?}", row.values);
                        normal += 1;
                    }
                    other => panic!("{other:?} {:?}", row.values),
                }
            }
        }
        // The exact form: where the net spans at most 1024 bits, its projection
        // at p = 1024 is exact and its conversion equals round(), subnormal
        // results included; overflow and underflow map to `NonRepresentable`
        // and +0.0.
        let span = match (
            magnitude.iter().position(|&l| l != 0),
            bit_length(&magnitude),
        ) {
            (Some(low), top) => top - (low * 64 + magnitude[low].trailing_zeros() as usize),
            (None, _) => 0,
        };
        if span > 1024 {
            continue;
        }
        exact_checked += 1;
        let exact = ctx::<16>(1024)
            .from_integer(negative, &magnitude, exponent)
            .unwrap();
        match (exact.to_binary64(), rounded, row.round) {
            (Binary64Outcome::Normal(x), Ok(r), Some(bits)) => {
                assert_eq!(x.to_bits(), r.to_bits());
                assert_eq!(r.to_bits(), bits);
            }
            (Binary64Outcome::Subnormal { value, .. }, Ok(r), Some(bits)) => {
                assert_eq!(value.to_bits(), r.to_bits());
                assert_eq!(r.to_bits(), bits);
            }
            (Binary64Outcome::Underflow { .. }, Ok(r), Some(0)) => assert_eq!(r.to_bits(), 0),
            (Binary64Outcome::Overflow { .. }, Err(_), None) => {}
            other => panic!("{other:?} {:?}", row.values),
        }
    }
    assert!(normal > 300, "{normal}");
    assert!(exact_checked > 200, "{exact_checked}");
}

#[test]
fn cancelling_contributions_are_exact_per_dof() {
    // RF-CANCEL's authored orders and V1's check L: the net is exact in every
    // order (the ledger's granularity is one term per contribution).
    for g in [1e5, 1e6, 1e7, 1e8] {
        for order in [[g, 0.3, -g], [g, -g, 0.3], [0.3, g, -g]] {
            let net = accumulate(&order).round().unwrap();
            assert_eq!(net, 0.3, "{order:?}");
        }
    }
    for order in [
        [1e80, 1e-8, -1e80],
        [1e80, -1e80, 1e-8],
        [1e-8, 1e80, -1e80],
    ] {
        assert_eq!(accumulate(&order).round().unwrap(), 1e-8, "{order:?}");
    }
}

// From adaptive_tests.rs.

#[test]
fn a_sums_rounding_charges_the_limbs_it_rounds() {
    // from_integer's input length is charged: a one-limb net against a net
    // spanning 1,075 bits (at least 17 limbs).
    let rounded = |terms: &[f64]| {
        let mut sum = super::super::wide_sum::ExactWideSum::new();
        for &t in terms {
            sum.add_binary64(t, false).unwrap();
        }
        let mut c = WideContext::<4>::new(128).unwrap();
        let before = sum.work().rounded_limbs;
        let _ = sum.round(&mut c).unwrap();
        sum.work().rounded_limbs - before
    };
    let narrow = rounded(&[1.0, 2.0]);
    let wide = rounded(&[1.0, f64::from_bits(1)]);
    assert!(narrow <= 2, "{narrow}");
    assert!((17..=20).contains(&wide), "{wide}");
}

#[test]
fn k4s_files_call_no_binary64_transcendental_or_fused_function() {
    // The lexer's self-control: names in comments and strings are ignored,
    // calls in code are found.
    let control = "// x.powi(2)\n/* y.sin() */ let s = \"z.exp()\"; let c = '('; let a = b.hypot(c); f.mul_add(1.0, 2.0);";
    assert_eq!(
        forbidden_calls(&code_only(control)),
        vec!["hypot", "mul_add"]
    );
    // R-1: of K4's files only `wide_sum.rs` stays in the build; the others left with the method.
    let files = [
        include_str!("../../src/structural/retained/wide_sum.rs"),
    ];
    for (k, text) in files.iter().enumerate() {
        let code = code_only(text);
        let found = forbidden_calls(&code);
        assert!(found.is_empty(), "file {k}: {found:?}");
        assert!(code.len() > 1000);
    }
}

/// Strips comments, string and character literals (a small Rust lexer).
fn code_only(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == '"' {
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push_str("\"\"");
            continue;
        }
        if c == '\'' && i + 2 < b.len() && (b[i + 2] == '\'' || b[i + 1] == '\\') {
            let mut j = i + 1;
            if b[j] == '\\' {
                j += 1;
            }
            while j < b.len() && b[j] != '\'' {
                j += 1;
            }
            i = j + 1;
            out.push_str("' '");
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

const FORBIDDEN: [&str; 26] = [
    "powi", "powf", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "sin", "cos",
    "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh",
    "hypot", "cbrt", "mul_add",
];

fn forbidden_calls(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let called = chars[i..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
            if called && FORBIDDEN.contains(&word.as_str()) {
                out.push(word);
            }
        } else {
            i += 1;
        }
    }
    out
}

// From bound_tests.rs.
#[test]
fn the_product_of_two_exact_sums_is_exact() {
    // a·b for signed multi-limb sums, against schoolbook integers.
    let mut rng = support::SplitMix64(support::seed_of("K4PRD5A3"));
    for _ in 0..200 {
        let na = (rng.next() % 5 + 1) as usize;
        let nb = (rng.next() % 5 + 1) as usize;
        let ma: Vec<u64> = (0..na).map(|_| rng.next()).collect();
        let mb: Vec<u64> = (0..nb).map(|_| rng.next()).collect();
        let (ea, eb) = (
            (rng.next() % 200) as i64 - 100,
            (rng.next() % 200) as i64 - 100,
        );
        let (sa, sb) = (rng.next() & 1 == 1, rng.next() & 1 == 1);
        let mut a = ExactWideSum::new();
        a.add_integer(sa, &ma, ea).unwrap();
        let mut b = ExactWideSum::new();
        b.add_integer(sb, &mb, eb).unwrap();
        let mut got = ExactWideSum::new();
        got.add_product_of(&a, &mut b, false).unwrap();
        let mut want = ExactWideSum::new();
        want.add_integer(sa != sb, &support::big_mul(&ma, &mb), ea + eb)
            .unwrap();
        // got − want = 0 exactly.
        got.add_scaled(&want, true, 1, 0).unwrap();
        assert_eq!(got.signum().unwrap(), 0);
    }
}

// From publication_tests.rs.
#[test]
fn clone_counter_delta_never_bills_inherited_work() {
    let mut source = ExactWideSum::new();
    source.add_binary64(1.0, false).unwrap();
    let inherited = source.work().checked_lme().exact().unwrap();
    let mut clone = CloneWork::new(&source);
    let (sign, sign_work) = clone.signum();
    assert_eq!(sign.unwrap(), 1);
    assert_eq!(sign_work.checked_lme().exact().unwrap(), 2);
    let mut ctx = WideContext::<16>::new(1024).unwrap();
    let (rounded, round_work) = clone.round(&mut ctx);
    assert_eq!(rounded.unwrap(), Wide::<16>::ONE);
    assert_eq!(round_work.checked_lme().exact().unwrap(), 6);
    assert_eq!(source.work().checked_lme().exact().unwrap(), inherited);
}
