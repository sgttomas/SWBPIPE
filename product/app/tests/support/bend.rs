//! An editable bend with separate flexibility factors in and out of plane.
use crate::support::*;

pub(super) fn elbow(list: &Capabilities, rotated: bool) -> Model {
    let mut data = json!(properties().records());
    if rotated {
        let section = data["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["kind"] == "section")
            .unwrap();
        section["fields"]["corrosion_allowance"]["entered"]["value"] = q(2., "mm");
    }
    let session = start(list, Model::open(&data.to_string()).unwrap());
    let mut steps = construction();
    let edits = &mut steps["arguments"]["changes"];
    let (tip, direction, load) = if rotated {
        (
            [0., 1., 1.],
            [0., 1., 0.],
            json!({
                "node":"tip", "axes":"model", "force_y":q(-600., "N"), "force_z":q(-800., "N"),
                "moment_x":q(800., "N*m"), "moment_y":q(-400., "N*m"), "moment_z":q(300., "N*m")
            }),
        )
    } else {
        (
            [1., 1., 0.],
            [1., 0., 0.],
            json!({
                "node":"tip", "axes":"model", "force_x":q(900., "N"), "moment_z":q(1000., "N*m")
            }),
        )
    };
    for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
        edits[1]["arguments"]["values"][axis] = q(tip[i], "m");
        edits[2]["arguments"]["values"][format!("local_y_{axis}")] = q(direction[i], "1");
    }
    edits[5]["arguments"]["values"] = load;
    edits[2]["operation"] = json!(
        operations()
            .operation("insert_component_symbol")
            .unwrap()
            .name
    );
    edits[2]["arguments"]["record"] = json!("bend");
    let bend = &mut edits[2]["arguments"]["values"];
    bend["name"] = json!("Steam elbow");
    bend["angle"] = q(90., "deg");
    bend["radius"] = q(1., "m");
    bend["geometry_source"] = json!("Invented arc");
    bend["modifier_source"] = json!("Invented factors");
    bend["flexibility_in_plane"] = q(2., "1");
    bend["flexibility_out_of_plane"] = q(3., "1");
    command(&session, None, "apply_changes", &steps).unwrap();
    Model::open(session.current().1.stored()).unwrap()
}
