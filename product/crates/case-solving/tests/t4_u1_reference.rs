//! T4-U1: the objective curved element against T4-I6's frozen references
//! (`validation/references/t4_i6/u1_reference_cases.json`; U1_REFERENCE B2,
//! B3 and B5.4). The element is the product's `CurvedBendMacroElement`
//! formed from (x_i, x_j, R, y_reference) and the section constants.
//!
//! - P4: |ΔK_ij| ≤ 1e-9·max|K_ref| on every case at every X, and RV2 S-4's
//!   diagonal-scaled |ΔK_ij| ≤ 1e-9·√(K_ii K_jj) (normative here).
//! - P1: for each rigid motion of the actual nodes and each row,
//!   |(K r)_r| ≤ 1e-11·Σ_c |K_rc r_c|, both sides formed exactly; on the
//!   frozen cases, P5's seeded elbows and T4-RV11 N-1's four elbows.
//! - P2: the exact rotation (x, y, z) → (z, x, y) gives P K Pᵀ to 1e-12 of
//!   max|K_ref|; each generic-rotation copy meets P4 against its own K.
//! - P3: K is bit-identical at every X.
//! - P5: no refusal on any case, control or seeded elbow.
use open_pipe_stress_curved_bend::CurvedBendMacroElement;
use open_pipe_stress_frame_kernel::exact_sum::ExactAccumulator;
use open_pipe_stress_frame_kernel::{FrameNode, Matrix12};
use serde_json::Value;

const REFERENCES: &str =
    include_str!("../../../reference/validation/references/t4_i6/u1_reference_cases.json");

const ROUND_01: &str =
    include_str!("../../../reference/validation/references/t4_i6/round_01/u1_reference_cases_r01.json");

const P4_CRITERION: f64 = 1e-9;
const P1_CRITERION: f64 = 1e-11;
const P2_CRITERION: f64 = 1e-12;

fn references() -> Value {
    serde_json::from_str(REFERENCES).expect("frozen reference JSON")
}

fn f(value: &Value) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::String(s) => s.parse::<f64>().unwrap(),
        other => panic!("not a number: {other}"),
    }
}

fn v3(value: &Value) -> [f64; 3] {
    let a = value.as_array().unwrap();
    [f(&a[0]), f(&a[1]), f(&a[2])]
}

fn matrix(value: &Value) -> [[f64; 12]; 12] {
    let mut out = [[0.0; 12]; 12];
    for (r, row) in value.as_array().unwrap().iter().enumerate() {
        for (c, entry) in row.as_array().unwrap().iter().enumerate() {
            out[r][c] = f(entry);
        }
    }
    out
}

struct Inputs {
    radius: f64,
    y: [f64; 3],
    e: f64,
    g: f64,
    a: f64,
    i: f64,
    j: f64,
    k_in: f64,
    k_out: f64,
}

fn element(xi: [f64; 3], xj: [f64; 3], p: &Inputs) -> CurvedBendMacroElement {
    CurvedBendMacroElement::new(
        FrameNode::new(0, xi).unwrap(),
        FrameNode::new(1, xj).unwrap(),
        p.radius,
        p.y,
        p.e,
        p.g,
        p.a,
        p.i,
        p.j,
        p.k_in,
        p.k_out,
    )
    .expect("P5: no refusal")
}

fn case_inputs(case: &Value) -> Inputs {
    let inputs = &case["inputs"];
    Inputs {
        radius: f(&inputs["R"]),
        y: v3(&inputs["y_reference"]),
        e: f(&inputs["E"]),
        g: f(&inputs["G"]),
        a: f(&inputs["A"]),
        i: f(&inputs["I"]),
        j: f(&inputs["J"]),
        k_in: f(&case["k_in"]),
        k_out: f(&case["k_out"]),
    }
}

fn max_abs(k: &[[f64; 12]; 12]) -> f64 {
    k.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()))
}

/// (P4 matrix-scale error, diagonal-scaled error), both against the reference.
fn agreement(k: &Matrix12, reference: &[[f64; 12]; 12]) -> (f64, f64) {
    let scale = max_abs(reference);
    let (mut p4, mut diagonal) = (0.0_f64, 0.0_f64);
    for r in 0..12 {
        for c in 0..12 {
            let difference = (k[r][c] - reference[r][c]).abs();
            p4 = p4.max(difference / scale);
            let pair = (reference[r][r] * reference[c][c]).abs().sqrt();
            if pair > 0.0 {
                diagonal = diagonal.max(difference / pair);
            } else if difference > 0.0 {
                diagonal = f64::INFINITY;
            }
        }
    }
    (p4, diagonal)
}

/// The six rigid motions of the actual nodes: three translations, and
/// rotations about node i (node j swings by ω × d, formed exactly from d).
fn rigid_modes(d: [f64; 3]) -> Vec<[f64; 12]> {
    let mut modes = Vec::new();
    for axis in 0..3 {
        let mut m = [0.0; 12];
        m[axis] = 1.0;
        m[6 + axis] = 1.0;
        modes.push(m);
    }
    for axis in 0..3 {
        let mut omega = [0.0; 3];
        omega[axis] = 1.0;
        let swing = [
            omega[1] * d[2] - omega[2] * d[1],
            omega[2] * d[0] - omega[0] * d[2],
            omega[0] * d[1] - omega[1] * d[0],
        ];
        let mut m = [0.0; 12];
        m[3 + axis] = 1.0;
        m[9 + axis] = 1.0;
        m[6..9].copy_from_slice(&swing);
        modes.push(m);
    }
    modes
}

/// Worst row-relative rigid-null residual (P1); `None` when a zero-scale row
/// has a nonzero residual.
fn null_residual(k: &Matrix12, d: [f64; 3]) -> Option<f64> {
    let mut worst = 0.0_f64;
    for mode in rigid_modes(d) {
        for row in k {
            let mut residual = ExactAccumulator::new();
            let mut magnitude = ExactAccumulator::new();
            for (kv, &u) in row.iter().zip(&mode) {
                residual.add_product(*kv, u).unwrap();
                magnitude.add_product(kv.abs(), u.abs()).unwrap();
            }
            let (r, m) = (residual.round().unwrap().abs(), magnitude.round().unwrap());
            if m == 0.0 {
                if r != 0.0 {
                    return None;
                }
            } else {
                worst = worst.max(r / m);
            }
        }
    }
    Some(worst)
}

fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[test]
fn t4_u1_frozen_cases_meet_p1_p3_p4_and_the_diagonal_scaled_criterion_at_every_x() {
    let data = references();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 49);
    let mut bands: Vec<(String, f64, f64, f64)> = Vec::new();
    let mut count = 0;
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let band = case["angle_label"].as_str().unwrap().to_string();
        let inputs = case_inputs(case);
        let reference = matrix(&case["K_global"]);
        let mut first: Option<Matrix12> = None;
        let nodes = case["nodes_by_X"].as_object().unwrap();
        assert!(nodes.len() >= 2, "{id}");
        for (x, pair) in nodes {
            let (xi, xj) = (v3(&pair["x_i"]), v3(&pair["x_j"]));
            let d = subtract(xj, xi);
            assert_eq!(d, v3(&case["inputs"]["d"]), "{id} X {x}: grid d");
            let k = element(xi, xj, &inputs).global_stiffness().unwrap();
            // P3: bit-identical at every X.
            match &first {
                None => first = Some(k),
                Some(k0) => {
                    for r in 0..12 {
                        for c in 0..12 {
                            assert_eq!(k[r][c].to_bits(), k0[r][c].to_bits(), "{id} X {x}: P3");
                        }
                    }
                }
            }
            let (p4, diagonal) = agreement(&k, &reference);
            assert!(p4 <= P4_CRITERION, "{id} X {x}: P4 {p4:e}");
            assert!(diagonal <= P4_CRITERION, "{id} X {x}: S-4 {diagonal:e}");
            let p1 = null_residual(&k, d).unwrap_or(f64::INFINITY);
            assert!(p1 <= P1_CRITERION, "{id} X {x}: P1 {p1:e}");
            match bands.iter_mut().find(|b| b.0 == band) {
                Some(b) => {
                    b.1 = b.1.max(p4);
                    b.2 = b.2.max(diagonal);
                    b.3 = b.3.max(p1);
                }
                None => bands.push((band.clone(), p4, diagonal, p1)),
            }
            count += 1;
        }
    }
    for (band, p4, diagonal, p1) in &bands {
        eprintln!(
            "T4-U1 band {band}: worst P4 {p4:.2e}, diagonal-scaled {diagonal:.2e}, P1 {p1:.2e}"
        );
    }
    assert_eq!(count, 48 * 5 + 2);
}

#[test]
fn t4_u1_acceptance_range_samples_meet_p1_p3_p4_and_the_diagonal_scaled_criterion() {
    // DEL-04-01 Design (acceptance range, guard part; T4-I6 round 01 item 8):
    // the ten frozen sample points from φ = 1e-3 to π − 1e-7 rad, in-plane
    // and skew, at X = 0 and X = 7.3e6 m (d bit-identical). The 1e-4 and
    // 1e-8 rad points are B2's bands above (every X); K-D5's margin on all of
    // them is NI's `kd5_acceptance_range_from_1e_8_rad_to_pi_at_ordinary_and_utm_coordinates`.
    let data: Value = serde_json::from_str(ROUND_01).expect("round 01 JSON");
    let samples = data["acceptance_range_samples"].as_array().unwrap();
    assert_eq!(samples.len(), 20);
    let (mut worst_p4, mut worst_diagonal, mut worst_p1) = (0.0_f64, 0.0_f64, 0.0_f64);
    for sample in samples {
        let id = sample["id"].as_str().unwrap();
        let inputs = &sample["inputs"];
        let p = Inputs {
            radius: f(&inputs["R"]),
            y: v3(&inputs["y_reference"]),
            e: f(&inputs["E"]),
            g: f(&inputs["G"]),
            a: f(&inputs["A"]),
            i: f(&inputs["I"]),
            j: f(&inputs["J"]),
            k_in: f(&inputs["k_in"]),
            k_out: f(&inputs["k_out"]),
        };
        let reference = matrix(&sample["K_global"]);
        let mut first: Option<Matrix12> = None;
        let nodes = sample["nodes_by_X"].as_object().unwrap();
        assert_eq!(nodes.len(), 2, "{id}");
        for (x, pair) in nodes {
            let pair = pair.as_array().unwrap();
            let (xi, xj) = (v3(&pair[0]), v3(&pair[1]));
            let d = subtract(xj, xi);
            assert_eq!(d, v3(&inputs["d"]), "{id} X {x}: d");
            let k = element(xi, xj, &p).global_stiffness().unwrap();
            match &first {
                None => first = Some(k),
                Some(k0) => {
                    for r in 0..12 {
                        for c in 0..12 {
                            assert_eq!(k[r][c].to_bits(), k0[r][c].to_bits(), "{id} X {x}: P3");
                        }
                    }
                }
            }
            let (p4, diagonal) = agreement(&k, &reference);
            assert!(p4 <= P4_CRITERION, "{id} X {x}: P4 {p4:e}");
            assert!(diagonal <= P4_CRITERION, "{id} X {x}: P4d {diagonal:e}");
            let p1 = null_residual(&k, d).unwrap_or(f64::INFINITY);
            assert!(p1 <= P1_CRITERION, "{id} X {x}: P1 {p1:e}");
            eprintln!("T4-U1 range {id} X {x}: P4 {p4:.2e}, P4d {diagonal:.2e}, P1 {p1:.2e}");
            worst_p4 = worst_p4.max(p4);
            worst_diagonal = worst_diagonal.max(diagonal);
            worst_p1 = worst_p1.max(p1);
        }
    }
    eprintln!(
        "T4-U1 acceptance range: worst P4 {worst_p4:.2e}, P4d {worst_diagonal:.2e}, P1 {worst_p1:.2e}"
    );
}

#[test]
fn t4_u1_exact_rotation_gives_the_permuted_matrix() {
    // P2: P maps (x, y, z) to (z, x, y); K(Px, Py) = P K Pᵀ to 1e-12.
    let permute = |v: [f64; 3]| [v[2], v[0], v[1]];
    let data = references();
    for case in data["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let mut inputs = case_inputs(case);
        let reference = matrix(&case["K_global"]);
        let pair = case["nodes_by_X"]
            .as_object()
            .unwrap()
            .values()
            .next()
            .unwrap();
        let (xi, xj) = (v3(&pair["x_i"]), v3(&pair["x_j"]));
        let base = element(xi, xj, &inputs).global_stiffness().unwrap();
        inputs.y = permute(inputs.y);
        let rotated = element(permute(xi), permute(xj), &inputs)
            .global_stiffness()
            .unwrap();
        // Global DOF index of (block b, component c) after P: c → (c + 1) mod 3.
        let map = |index: usize| 3 * (index / 3) + (index % 3 + 1) % 3;
        let scale = max_abs(&reference);
        let mut worst = 0.0_f64;
        for r in 0..12 {
            for c in 0..12 {
                worst = worst.max((rotated[map(r)][map(c)] - base[r][c]).abs() / scale);
            }
        }
        assert!(worst <= P2_CRITERION, "{id}: P2 {worst:e}");
    }
}

#[test]
fn t4_u1_large_coordinate_controls_are_formed_and_meet_p1_and_p4() {
    // B5.4: eight elbows at X ≈ 5e6 and 7.3e6 that the centre-based element
    // refused (radius mismatch); each carries its own frozen K.
    let data = references();
    let controls = data["utm_controls_refused_today"]["cases"]
        .as_array()
        .unwrap();
    assert_eq!(controls.len(), 8);
    for control in controls {
        let section = &control["section"];
        let k_factor = f(&control["k"]);
        let inputs = Inputs {
            radius: f(&control["R"]),
            y: v3(&control["y_reference"]),
            e: f(&section["e"]),
            g: f(&section["g"]),
            a: f(&section["a"]),
            i: f(&section["i"]),
            j: f(&section["j"]),
            k_in: k_factor,
            k_out: k_factor,
        };
        let (xi, xj) = (v3(&control["x_i"]), v3(&control["x_j"]));
        let k = element(xi, xj, &inputs).global_stiffness().unwrap();
        let (p4, diagonal) = agreement(&k, &matrix(&control["K_global"]));
        let p1 = null_residual(&k, subtract(xj, xi)).unwrap_or(f64::INFINITY);
        eprintln!(
            "T4-U1 control X {}: P4 {p4:.2e}, diagonal-scaled {diagonal:.2e}, P1 {p1:.2e}",
            f(&control["X"])
        );
        assert!(p4 <= P4_CRITERION && diagonal <= P4_CRITERION && p1 <= P1_CRITERION);
    }
}

/// A seeded linear congruential generator (no dependency): uniform in [0, 1).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn t4_u1_seeded_elbows_at_every_x_are_formed() {
    // P5 with T4-I6 round 01 §8's generator (RV2 N-8): for each X ∈ {0, 5e5,
    // 2e6, 5e6, 7.3e6}, N = 2,000 elbows: φ uniform in [1e-4, π − 1e-6] plus a
    // stratum of N/10 with φ log-uniform in [1e-9, 1e-4]; |d| uniform in
    // [0.05, 2] m on the 2⁻³⁰ grid, R derived; y random with |y⊥|/|y| ≥ 1e-3;
    // node i on the 2⁻³⁰ grid near (X, 0.7X, 0). Binary64 R ≤ L/2 and angles
    // outside [1e-9, π − 1e-9] are legitimate refusals, excluded by
    // construction (counted). Every other elbow must form: no radius refusal.
    // P1 ≤ 1e-11 is asserted on every formed elbow: with the global-frame
    // assembly (T4-I33; Aᵀ K_t A and H over the global chord) the rigid
    // motions of the actual nodes are annihilated to rounding of the formed
    // products. Under the former Tᵀ K T transform, generic small-angle chords
    // near a coordinate plane reached about 5e-11 (T4-RV11 N-1).
    let grid = |v: f64| (v * 2f64.powi(30)).round() / 2f64.powi(30);
    let pi = std::f64::consts::PI;
    let mut rng = Lcg(20261010);
    let (mut formed, mut excluded, mut worst, mut over) = (0usize, 0usize, 0.0_f64, 0usize);
    for x in [0.0, 5.0e5, 2.0e6, 5.0e6, 7.3e6] {
        for n in 0..2000 {
            let phi = if n % 10 == 0 {
                (1e-9_f64.ln() + (1e-4_f64.ln() - 1e-9_f64.ln()) * rng.next()).exp()
            } else {
                1e-4 + (pi - 1e-6 - 1e-4) * rng.next()
            };
            let length = 0.05 + 1.95 * rng.next();
            let z = 2.0 * rng.next() - 1.0;
            let t = 2.0 * pi * rng.next();
            let w = (1.0 - z * z).sqrt();
            let d = [
                grid(length * w * t.cos()),
                grid(length * w * t.sin()),
                grid(length * z),
            ];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let radius = l / (2.0 * (0.5 * phi).sin());
            let y = loop {
                let y = [
                    2.0 * rng.next() - 1.0,
                    2.0 * rng.next() - 1.0,
                    2.0 * rng.next() - 1.0,
                ];
                let ny = (y[0] * y[0] + y[1] * y[1] + y[2] * y[2]).sqrt();
                let along = (y[0] * d[0] + y[1] * d[1] + y[2] * d[2]) / l;
                if (ny * ny - along * along).max(0.0).sqrt() >= 1e-3 * ny {
                    break y;
                }
            };
            let xi = [
                grid(x + 10.0 * rng.next()),
                grid(0.7 * x + 10.0 * rng.next()),
                grid(10.0 * rng.next()),
            ];
            let xj = [xi[0] + d[0], xi[1] + d[1], xi[2] + d[2]];
            assert_eq!(subtract(xj, xi), d, "d is exact on the grid");
            let admissible = radius > 0.5 * l
                && open_pipe_stress_curved_bend::arc_geometry(d, radius, y)
                    .map(|arc| (1e-9..=pi - 1e-9).contains(&arc.included_angle))
                    .unwrap_or(false);
            if !admissible {
                excluded += 1;
                continue;
            }
            let inputs = Inputs {
                radius,
                y,
                e: 2.0e11,
                g: 8.0e10,
                a: 0.005969026041820614,
                i: 2.700984283923829e-05,
                j: 5.401968567847658e-05,
                k_in: 1.0,
                k_out: 1.0,
            };
            let k = CurvedBendMacroElement::new(
                FrameNode::new(0, xi).unwrap(),
                FrameNode::new(1, xj).unwrap(),
                inputs.radius,
                inputs.y,
                inputs.e,
                inputs.g,
                inputs.a,
                inputs.i,
                inputs.j,
                inputs.k_in,
                inputs.k_out,
            )
            .and_then(|element| element.global_stiffness())
            .unwrap_or_else(|error| panic!("P5: X {x} phi {phi:e} R {radius:e}: {error}"));
            let p1 = null_residual(&k, d).unwrap_or(f64::INFINITY);
            worst = worst.max(p1);
            over += usize::from(p1 > P1_CRITERION);
            formed += 1;
        }
    }
    eprintln!(
        "T4-U1 P5 (round 01 §8): {formed} formed, {excluded} excluded by construction; P1 worst {worst:.2e}, {over} above 1e-11"
    );
    assert_eq!(formed + excluded, 10_000);
    assert!(excluded <= 10, "{excluded}");
    assert_eq!(over, 0, "P1 worst {worst:e}");
}

#[test]
fn t4_u1_rv11_n1_elbows_meet_p1() {
    // T4-RV11 N-1's four elbows (log-uniform φ draws in [1e-9, 1e-4] whose
    // chords lie near a coordinate plane), on which the former Tᵀ K T
    // transform left P1 at 1.0e-11 to 4.5e-11 (T4-I19's diagnosis): (d, y, R),
    // node i at the origin (K depends on the nodes only through d).
    let elbows: [([f64; 3], [f64; 3], f64); 4] = [
        (
            [0.024672691710293293, -4.021357744932175e-5, 0.6464859284460545],
            [-0.31430255397381157, -0.07981513896770398, 0.06774713974206059],
            4.2370895004487495e4,
        ),
        (
            [1.3433524016290903, 0.13798359408974648, -5.218293517827988e-5],
            [0.5904316982015319, -0.7736233599549613, 0.7067083267827372],
            9.27420310689147e4,
        ),
        (
            [-1.0250879535451531, -2.7502886950969696e-5, 0.0750848576426506],
            [-0.13612592591141626, -0.19489057165189028, 0.356589971170838],
            8.564584211705972e8,
        ),
        (
            [0.1278043258935213, -0.0023355260491371155, -1.4794990420341492e-5],
            [0.6476096088456043, 0.854360256689352, 0.578022375130403],
            1.757330817536396e5,
        ),
    ];
    for (d, y, radius) in elbows {
        let k = CurvedBendMacroElement::new(
            FrameNode::new(0, [0.0; 3]).unwrap(),
            FrameNode::new(1, d).unwrap(),
            radius,
            y,
            2.0e11,
            8.0e10,
            0.005969026041820614,
            2.700984283923829e-05,
            5.401968567847658e-05,
            1.0,
            1.0,
        )
        .and_then(|element| element.global_stiffness())
        .unwrap();
        let p1 = null_residual(&k, d).unwrap_or(f64::INFINITY);
        eprintln!("T4-RV11 N-1 elbow d {d:?}: P1 {p1:.2e}");
        assert!(p1 <= P1_CRITERION, "d {d:?}: P1 {p1:e}");
    }
}

use open_pipe_stress_frame_kernel::open_pipe_stress_curved_bend;
