use open_pipe_stress_curved_bend::CurvedBendMacroElement;
use open_pipe_stress_frame_kernel::load_ledger::LoadLedger;
use open_pipe_stress_frame_kernel::structural::{solve_structural_dense, StructuralSystem};
use open_pipe_stress_frame_kernel::{element_dof_map, FrameElement, FrameNode, FrameSection};
#[cfg(moved)]
use open_pipe_stress_frame_kernel::{
    open_pipe_stress_curved_bend, open_pipe_stress_nonlinear_integration,
};
use open_pipe_stress_nonlinear_integration::{
    structural_adapter::AssemblyEvidence, CurvedBendStiffnessElement, LinearSolveMode,
};
use serde_json::{from_value, json, Value};
use std::io::{self, BufRead};
fn point(index: usize, p: &[f64]) -> FrameNode {
    FrameNode::new(index, [p[0], p[1], p[2]]).unwrap()
}
fn bend(i: usize, j: usize, a: &[f64]) -> Result<CurvedBendMacroElement, String> {
    CurvedBendMacroElement::new(
        point(i, a),
        point(j, &a[3..]),
        a[6],
        [a[7], a[8], a[9]],
        a[10],
        a[11],
        a[12],
        a[13],
        a[14],
        a[15],
        a[16],
    )
    .map_err(|e| format!("{e:?}"))
}
fn solve(row: &Value) -> Result<Value, String> {
    let nodes: Vec<[f64; 3]> = from_value(row["nodes"].clone()).unwrap();
    let loads: Vec<(usize, f64)> = from_value(row["loads"].clone()).unwrap();
    let springs: Vec<(usize, f64)> = from_value(row["springs"].clone()).unwrap();
    let rigid: Vec<usize> = from_value(row["rigid"].clone()).unwrap();
    let n = 6 * nodes.len();
    let mut force = vec![0.0; n];
    for (i, v) in loads {
        force[i] += v;
    }
    let free: Vec<_> = (0..n).filter(|d| !rigid.contains(d)).collect();
    let prescribed: Vec<_> = rigid.iter().map(|&i| (i, 0.)).collect();
    if row["entry"] == "solve_structural_dense" {
        let stiffness: Vec<Vec<f64>> = from_value(row["matrix"].clone()).unwrap();
        let system = StructuralSystem {
            stiffness: &stiffness,
            force: &force,
            free_dofs: &free,
            prescribed: &prescribed,
            contributions: None,
            contribution_groups: None,
            symmetry: None,
        };
        return solve_structural_dense(&system)
            .map(|s| json!(s.displacements))
            .map_err(|e| format!("{e:?}"));
    }
    assert_eq!(row["entry"], "solve_assembled");
    let mut stiffness = vec![vec![0.; n]; n];
    let mut frames = Vec::new();
    let mut slots = Vec::new();
    for i in 0..nodes.len() - 1 {
        let a: Vec<f64> = from_value(row["elements"][i].clone()).unwrap();
        assert_eq!(&a[..3], &nodes[i]);
        assert_eq!(&a[3..6], &nodes[i + 1]);
        let k = if a[6] == 0.0 {
            let s = FrameSection::new(a[10], a[11], a[12], a[13], a[13], a[14]).unwrap();
            let e = FrameElement::new(point(i, &a), point(i + 1, &a[3..]), s, [a[7], a[8], a[9]])
                .unwrap();
            frames.push(e);
            e.global_stiffness().map_err(|e| format!("{e:?}"))?
        } else {
            let e = bend(i, i + 1, &a)?;
            let slot = CurvedBendStiffnessElement::from_macro_element(format!("bend-{i}"), &e)
                .map_err(|e| format!("{e:?}"))?;
            let k = slot.global_stiffness;
            slots.push(slot);
            k
        };
        let map = element_dof_map(i, i + 1);
        for r in 0..12 {
            for c in 0..12 {
                stiffness[map[r]][map[c]] += k[r][c];
            }
        }
    }
    for &(i, v) in &springs {
        stiffness[i][i] += v;
    }
    let evidence = AssemblyEvidence::new(nodes.len(), &frames, &[], &slots, &springs)
        .map_err(|e| format!("{e:?}"))?;
    let mut ledger = LoadLedger::new();
    for (i, &v) in force.iter().enumerate() {
        if v != 0.0 {
            ledger.push(format!("load:{i}"), i, v);
        }
    }
    let assembled = ledger.finish(n).unwrap();
    assert_eq!(assembled.values(), force);
    let mode = match row["mode"].as_str().unwrap() {
        "sparse" => LinearSolveMode::SparseInteractive,
        "dense" => LinearSolveMode::DenseScrutiny,
        _ => panic!(),
    };
    evidence
        .solve_assembled(&stiffness, &assembled, &free, &prescribed, mode)
        .map(|s| json!(s.displacements))
        .map_err(|e| format!("{e:?}"))
}
fn run(row: &Value) -> Result<Value, String> {
    if let Some(values) = row.get("annular_bits") {
        let bits: [u64; 17] = from_value(values.clone()).unwrap();
        let element = bend(0, 1, &bits.map(f64::from_bits))?;
        let axes = element.geometry().map_err(|e| format!("{e:?}"))?.local_axes;
        let flexibility = element.end_flexibility().map_err(|e| format!("{e:?}"))?;
        let stiffness = element.global_stiffness().map_err(|e| format!("{e:?}"))?;
        return Ok(json!({
            "axes": axes.map(|row| row.map(f64::to_bits)),
            "flexibility": flexibility.map(|row| row.map(f64::to_bits)),
            "stiffness": stiffness.map(|row| row.map(f64::to_bits)),
        }));
    }
    if row.get("entry").is_some() {
        return solve(row);
    }
    let a: Vec<f64> = from_value(row["args"].clone()).unwrap();
    let e = bend(0, 1, &a)?;
    match a.len() {
        17 => e
            .global_stiffness()
            .map(|k| json!(k))
            .map_err(|e| format!("{e:?}")),
        20 => e
            .consistent_uniform_nodal_loads([a[17], a[18], a[19]])
            .map(|v| json!(v))
            .map_err(|e| format!("{e:?}")),
        _ => panic!(),
    }
}
fn main() {
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
        println!("{}", json!({"key":row["key"], "result":run(&row)}));
    }
}
