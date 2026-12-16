use open_pipe_stress_canonical_json::model::Model;
use serde_json::{json, Value};

pub fn document() -> Model {
    let person = json!({"author":"person","origin":{"kind":"entered"},"pending":false});
    let pending =
        json!({"author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true});
    let field = |v: Value| json!({"entered":{"source":person, "value":v}});
    let kept = |name: &str| {
        json!([{"id":name,"kind":"free_text","file":"trial.pcf",
        "source_record":"part 7","key":"SERVICE","bytes":[32,0,255,9,13,10]}])
    };
    let entered = |note: Option<&str>| {
        let mut source = pending.clone();
        if let Some(note) = note {
            source["note"] = json!(note);
        }
        json!({"entered":{"source":source,"value":{"value":1.0,"unit":"m"}}})
    };
    let q = |v: f64, unit: &str| field(json!({"value":v,"unit":unit}));
    let imported = json!({"author":"person","origin":{"kind":"imported","file":"trial.pcf","record":"pipe:1"},"pending":false});
    let raw = json!({
        "schema_version":"1.0.0",
        "project":{"kind":"project","id":"project","source":person,"fields":{
            "up":field(json!("+Z")),"near_node_distance":q(4.,"mm")}},
        "records":[
            {"kind":"node","id":"node","source":person,"fields":{
                "number":{"offered":"23"},"x":entered(Some("First survey")),"y":entered(None)}},
            {"kind":"node","id":"end","source":person,"fields":{"name":field(json!("Outlet")),
                "x":q(2000.,"mm"),"y":q(0.,"m"),"z":q(0.,"in")}},
            {"kind":"pipe","id":"pipe","source":person,"kept":kept("raw-pipe"),"fields":{
                "from_node":field(json!("node")),"to_node":field(json!("end")),"line":field(json!("line")),
                "imported_weight":{"entered":{"source":imported,"value":{"value":6.0,"unit":"kg/m"}}},
                "section_weight":q(70.,"N/m")}},
            {"kind":"line","id":"line","source":person,"kept":kept("raw-line"),
                "fields":{"elements":field(json!(["pipe"]))}},
            {"kind":"support","id":"support","source":person,"kept":kept("raw-support"),
                "fields":{"node":field(json!("node"))}},
            {"kind":"node","id":"origin","source":person,"fields":{
                "x":q(0.,"m"),"y":q(0.,"m"),"z":q(0.,"m")}},
            {"kind":"section","id":"section","source":person,"fields":{
                "outside_diameter":q(200.,"mm"),"wall_thickness":q(10.,"mm")}},
            {"kind":"material","id":"material","source":person,"fields":{
                "elastic_modulus":q(200.,"GPa"),"shear_modulus":q(77.,"GPa")}},
            {"kind":"case","id":"case","source":person,"fields":{"loads":field(json!(["load"]))}},
            {"kind":"point_load","id":"load","source":person,"fields":{
                "node":field(json!("end")),"axes":field(json!("model")),"force_y":q(1000.,"N")}},
            {"kind":"node","id":"unused-node","source":person,"fields":{}},
            {"kind":"pipe","id":"spare-pipe","source":person,"kept":kept("spare-attr"),"fields":{}},
            {"kind":"case","id":"base-case","source":person,"fields":{"loads":field(json!([]))}},
            {"kind":"combination","id":"total","source":person,"fields":{"method":field(json!("algebraic"))}},
            {"kind":"term","id":"first-term","source":person,"fields":{
                "combination":field(json!("total")),"operand":field(json!("base-case")),
                "factor":q(2.0,"1")}},
            {"kind":"section","id":"bound-size","source":person,"fields":{
                "outside_diameter":q(180.,"mm"),"wall_thickness":q(8.,"mm")}},
            {"kind":"pipe","id":"bound-pipe","source":person,"kept":kept("bound-attr"),"fields":{
                "section":field(json!("bound-size"))}},
            {"kind":"wind_span","id":"wind-extent","source":person,"fields":{
                "element":field(json!("bound-pipe")),"start_fraction":q(0.,"1"),"end_fraction":q(0.5,"1")}},
            {"kind":"joint_axes","id":"spare-frame","source":person,"fields":{
                "xx":q(1.,"1"),"xy":q(0.,"1"),"xz":q(0.,"1"),
                "yx":q(0.,"1"),"yy":q(1.,"1"),"yz":q(0.,"1"),
                "zx":q(0.,"1"),"zy":q(0.,"1"),"zz":q(1.,"1")}},
            {"kind":"node","id":"bend-start","source":person,"fields":{"x":q(0.,"m"),"y":q(4.,"m"),"z":q(0.,"m")}},
            {"kind":"node","id":"bend-end","source":person,"fields":{"x":q(2.,"m"),"y":q(4.,"m"),"z":q(0.,"m")}},
            {"kind":"bend","id":"fitting","source":person,"kept":kept("original-elbow"),"fields":{
                "from_node":field(json!("bend-start")),"to_node":field(json!("bend-end")),
                "geometry_source":field(json!("Invented bend")),"radius":q(1.,"m"),"angle":q(180.,"deg"),
                "flexibility_in_plane":q(1.2,"1"),"flexibility_out_of_plane":q(1.1,"1"),
                "modifier_source":field(json!("Entered test factors"))}},
            {"kind":"intensification","id":"original-factors","source":person,"fields":{
                "element":field(json!("fitting")),"place":field(json!("start")),
                "in_plane":q(1.25,"1"),"out_of_plane":q(1.35,"1")}},
            {"kind":"rule_pack_ref","id":"earlier-pack","source":person,"fields":{
                "name":field(json!("Invented pack")),"version":field(json!("1")),
                "checksum":field(json!("a".repeat(64))),
                "redistribution_status":field(json!("invented_non_engineering_example"))}}
        ]
    });
    Model::open(&raw.to_string()).unwrap()
}
