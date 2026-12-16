//! Observation in a disposable copy of case solving, after the final solve.
//! Keep the producer's rows only here, as an independent oracle for both read paths.
use super::{MechanicsEnvelope, ResultItem};
use open_pipe_stress_result_export::reader::{
    Basis, Builder, ComponentBody, Filter, Frame, Held, Identity, Kinds, Metadata, Query, Row,
};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, OnceLock};

fn row(item: ResultItem) -> Row {
    Row {
        id: item.id,
        kind: item.kind,
        unit: item.unit,
        entity_ref: item.entity_ref,
        value: Some(item.value),
        basis_ref: item.basis_ref.map(|r| Basis::new(r.ref_type, r.ref_id)),
        metadata: item.metadata.map(|m| Metadata {
            component: m.component,
            coordinate_system: m.coordinate_system,
            location: m.location,
            basis: m.basis,
            sign_convention: m.sign_convention,
        }),
        component_body: item.component_body.map(|b| ComponentBody {
            component_ref: b.component_ref,
            stiffness_scale: b.stiffness_scale,
            section_role: b.section_role.into(),
        }),
        source_result_refs: item.source_result_refs,
    }
}

fn same(expected: &ResultItem, actual: &Row) {
    assert_eq!(expected.value.to_bits(), actual.value.unwrap().to_bits());
    assert_eq!(
        expected
            .component_body
            .as_ref()
            .map(|b| b.stiffness_scale.to_bits()),
        actual
            .component_body
            .as_ref()
            .map(|b| b.stiffness_scale.to_bits())
    );
    // Compare the two public descriptions independently of the adapter above.
    assert_eq!(
        serde_json::to_value(expected).unwrap(),
        serde_json::to_value(actual).unwrap()
    );
}

pub(super) fn read(mut envelope: MechanicsEnvelope) -> MechanicsEnvelope {
    static KINDS: OnceLock<Arc<Kinds>> = OnceLock::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let kinds =
        KINDS.get_or_init(|| Arc::new(Kinds::discover(&root.join("../results/kinds")).unwrap()));
    let mut builder = Builder::new(envelope.results.len()).unwrap();
    let mut groups = BTreeMap::new();
    for (i, item) in envelope.results.iter().enumerate() {
        if let Some(basis) = &item.basis_ref {
            let key = (&basis.ref_type, &basis.ref_id, &item.kind);
            groups.entry(key).or_insert_with(Vec::new).push(i);
        }
        builder.push(row(item.clone())).unwrap();
    }
    let identity = Identity {
        solve: envelope.run_id.clone(),
        state: envelope.model_ref.clone(),
        revision: 1,
    };
    let frame = Frame::open(builder.finish().unwrap()).unwrap();
    let held = Held::new(identity.clone(), frame, kinds.clone()).unwrap();
    let count = envelope.results.len();
    assert_eq!(held.len(), count);
    let mut returned = Vec::with_capacity(count);
    let limit = 127;
    for offset in (0..count).step_by(limit) {
        let page = held
            .page(&Query {
                filter: Filter::default(),
                sort: None,
                offset,
                limit,
                locate: None,
            })
            .unwrap();
        assert_eq!(page.identity, &identity);
        assert_eq!((page.total, page.offset), (count, offset));
        assert_eq!(page.rows.len(), limit.min(count - offset));
        for entry in page.rows {
            assert_eq!(entry.ordinal, returned.len());
            same(&envelope.results[entry.ordinal], &entry.row);
            returned.push(entry.row.value.unwrap());
        }
    }
    let mut indexed = 0;
    let arrays = groups.len();
    for ((ty, id, kind), ordinals) in groups {
        let array = held.array(&Basis::new(ty, id), kind).unwrap();
        assert_eq!(array.identity, &identity);
        assert_eq!(array.entries.len(), ordinals.len());
        for (entry, ordinal) in array.entries.into_iter().zip(ordinals) {
            assert_eq!(entry.ordinal, ordinal);
            same(&envelope.results[ordinal], &entry.row);
            assert_eq!(
                entry.row.value.unwrap().to_bits(),
                returned[ordinal].to_bits()
            );
            returned[ordinal] = entry.row.value.unwrap();
            indexed += 1;
        }
    }
    assert_eq!(returned.len(), count);
    // The independent comparisons receive the readings, including page-only input records.
    for (item, value) in envelope.results.iter_mut().zip(returned) {
        item.value = value;
    }
    let record = format!("{count} {arrays} {indexed}\n");
    let mut trace = OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("observed-reads"))
        .unwrap();
    trace.write_all(record.as_bytes()).unwrap();
    envelope
}
