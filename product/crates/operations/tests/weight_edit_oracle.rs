//! Edit many pipes and compare each weight with a force fixed in space and an arm carried by the pipe.
//! Where the record leaves local y or the gravity axis open, try many and accept only one common answer.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{q, row, text};
use open_pipe_stress_canonical_json::model::Model;
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use requests::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use weights::*;

const WORLDS: usize = 300;

fn plus(a: Point, b: Point, t: f64) -> Point {
    std::array::from_fn(|i| a[i] + t * b[i])
}
fn inner(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn size(a: Point) -> f64 {
    inner(a, a).sqrt()
}
fn unit(a: Point) -> Point {
    a.map(|v| v / size(a))
}
fn far(a: Point, b: Point) -> f64 {
    size(plus(a, b, -1.))
}
fn triad(chord: Point, y: Point) -> [Point; 3] {
    let x = unit(chord);
    let z = unit(cross(x, y));
    [x, cross(z, x), z]
}
fn out(axes: [Point; 3], v: Point) -> Point {
    std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * v[j]).sum())
}
fn into(axes: [Point; 3], v: Point) -> Point {
    axes.map(|a| inner(a, v))
}

struct Draw(u64);
impl Draw {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }
    fn of(&mut self, list: &[Point]) -> Point {
        list[self.below(list.len())]
    }
    fn any(&mut self) -> Point {
        std::array::from_fn(|_| self.below(2001) as f64 / 1000. - 1.0003)
    }
}

const LEVEL: [Point; 7] = [
    [2., 0., 0.],
    [0., 3., 0.],
    [-2., 0., 0.],
    [3., 4., 0.],
    [-1., 2., 0.],
    [1., 1., 0.],
    [4., -3., 0.],
];
const ANY: [Point; 8] = [
    [0., 0., 2.],
    [0., 0., -3.],
    [1., 2., 2.],
    [2., 0., -1.],
    [0., -3., 4.],
    [1., 1., 1.],
    [2., 0., 0.],
    [0., 1., 0.],
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Weight {
    force: Point,
    offset: Point,
    couple: Point,
}

#[derive(Clone, Copy, Debug)]
struct Pipe {
    ends: [Point; 2],
    y: Option<Point>,
}

impl Pipe {
    fn chord(&self) -> Point {
        plus(self.ends[1], self.ends[0], -1.)
    }
    fn valid(&self) -> Option<Point> {
        self.y
            .filter(|y| size(cross(unit(*y), unit(self.chord()))) > 1e-9)
    }
}

#[derive(Clone, Copy, Debug)]
enum Edit {
    Place(usize, Point),
    Aim(Point),
    Join(usize, Option<Point>),
}

#[derive(Debug)]
struct World {
    pipe: Pipe,
    spare: Point,
    local: bool,
    weight: Weight,
    // Why: Each of these is a separate explicit weight force in the same case.
    witnesses: Vec<Point>,
    edits: Vec<Edit>,
}

fn world(draw: &mut Draw) -> World {
    let level = draw.below(3) != 0;
    let step = |draw: &mut Draw| {
        if level {
            draw.of(&LEVEL)
        } else {
            draw.of(&ANY)
        }
    };
    let start = draw.of(&[[0.; 3], [1., -2., 3.]]);
    let end = plus(start, step(draw), 1.);
    let aim = |draw: &mut Draw| {
        if draw.below(2) == 0 {
            draw.of(&LEVEL)
        } else {
            draw.of(&ANY)
        }
    };
    let mut pipe = Pipe {
        ends: [start, end],
        y: Some(aim(draw)),
    };
    if draw.below(5) == 0 {
        pipe.y = None;
    } else if draw.below(12) == 0 {
        pipe.y = Some(pipe.chord());
    }
    let gravity = if level || draw.below(2) == 0 {
        [0., 0., -9.]
    } else {
        draw.of(&ANY)
    };
    let mut weight = Weight {
        force: gravity,
        offset: [0.; 3],
        couple: [0.; 3],
    };
    if draw.below(3) == 0 {
        weight.offset = draw.of(&[LEVEL, LEVEL].concat());
    }
    if draw.below(2) == 0 {
        weight.couple = cross(draw.of(&[&LEVEL[..], &ANY[..]].concat()), gravity);
        if draw.below(8) == 0 {
            weight.couple = draw.of(&ANY);
        }
        if draw.below(2) == 0 {
            weight.force = [0.; 3];
        }
    }
    let local = draw.below(3) != 0;
    if let Some(y) = pipe.valid().filter(|_| local) {
        let axes = triad(pipe.chord(), y);
        weight = Weight {
            force: into(axes, weight.force),
            offset: into(axes, weight.offset),
            couple: into(axes, weight.couple),
        };
    }
    let witnesses = match draw.below(6) {
        0 => vec![],
        1 => vec![gravity, draw.of(&ANY)],
        _ => vec![gravity, gravity.map(|v| -2. * v)],
    };
    let spare = plus(start, step(draw), 2.);
    let edits = (0..=draw.below(3))
        .map(|_| match draw.below(4) {
            0 => {
                let end = draw.below(2);
                let from = pipe.ends[1 - end];
                Edit::Place(end, plus(from, step(draw), [1., -1.][draw.below(2)]))
            }
            1 => Edit::Aim(aim(draw)),
            2 => Edit::Join(draw.below(2), Some(aim(draw))),
            _ => Edit::Join(draw.below(2), None),
        })
        .collect();
    World {
        pipe,
        spare,
        local,
        weight,
        witnesses,
        edits,
    }
}

/// Where the arm goes: the pipe swings to its new chord with the local y it had.
fn swing(old: Pipe, new: Pipe, y: Point) -> Option<impl Fn(Point) -> Point> {
    let turned = Pipe { y: Some(y), ..new };
    turned.valid()?;
    let [a, b] = [old.chord(), new.chord()].map(|chord| triad(chord, y));
    Some(move |v| out(b, into(a, v)))
}

fn couples(world: &World, seen: Weight, turn: &dyn Fn(Point) -> Point) -> Vec<(Point, Point)> {
    let couple = seen.couple;
    if size(couple) == 0. {
        return vec![([0.; 3], [0.; 3])];
    }
    let lines = if size(seen.force) > 0. {
        vec![seen.force]
    } else {
        world.witnesses.clone()
    };
    let fits = lines.first().is_some_and(|g| {
        inner(*g, couple).abs() < 1e-9 * size(*g) * size(couple)
            && lines.iter().all(|h| size(cross(unit(*g), unit(*h))) < 1e-9)
    });
    let axes = if fits {
        vec![unit(lines[0])]
    } else {
        let side = if unit(couple)[0].abs() < 0.6 {
            [1., 0., 0.]
        } else {
            [0., 1., 0.]
        };
        let [_, a, b] = triad(couple, side);
        (0..9)
            .map(|i| {
                let t = 0.31 + 0.37 * f64::from(i);
                plus(a.map(|v| v * t.cos()), b, t.sin())
            })
            .collect()
    };
    axes.into_iter()
        .map(|g| {
            // Why: Any length along gravity could be part of the arm. The second vector is its effect per metre.
            let arm = cross(g, couple);
            (cross(turn(arm), g), cross(turn(g), g))
        })
        .collect()
}

/// Every weight the record allows after one edit. None means that the edit has no single answer.
fn answer(world: &World, old: Pipe, new: Pipe, entered: Weight, draw: &mut Draw) -> Option<Weight> {
    let straight = far(unit(old.chord()), unit(new.chord())) < 1e-12;
    let rolls = match old.valid() {
        Some(y) => vec![y],
        // Why: A chord that keeps its line under an unknown local y leaves every entry as it was.
        None if straight => return Some(entered),
        None => (0..40).map(|_| draw.any()).collect(),
    };
    let mut found: Option<Weight> = None;
    for y in rolls {
        let seen = if world.local {
            let axes = triad(old.chord(), y);
            Weight {
                force: out(axes, entered.force),
                offset: out(axes, entered.offset),
                couple: out(axes, entered.couple),
            }
        } else {
            entered
        };
        let moves = size(entered.offset) > 0. || size(entered.couple) > 0.;
        let (offset, options) = if moves {
            let turn = swing(old, new, y)?;
            (turn(seen.offset), couples(world, seen, &turn))
        } else {
            ([0.; 3], vec![([0.; 3], [0.; 3])])
        };
        for (couple, loose) in options {
            if size(loose) > 1e-10 {
                return None;
            }
            let mut next = Weight {
                force: seen.force,
                offset,
                couple,
            };
            if world.local {
                let axes = triad(new.chord(), new.valid().or(new.y.is_none().then_some(y))?);
                next = Weight {
                    force: into(axes, next.force),
                    offset: into(axes, next.offset),
                    couple: into(axes, next.couple),
                };
            }
            if found.is_some_and(|w| apart_by(w, next) > 1e-8) {
                return None;
            }
            found = Some(next);
        }
    }
    found
}

fn apart_by(a: Weight, b: Weight) -> f64 {
    far(a.force, b.force)
        .max(far(a.offset, b.offset))
        .max(far(a.couple, b.couple))
}

fn point_at(at: Point, unit: &str) -> Value {
    KEYS.into_iter()
        .zip(at)
        .map(|(key, value)| (key.to_owned(), json!({"value":value,"unit":unit})))
        .collect()
}

impl World {
    fn model(&self) -> Model {
        let [a, b] = self.pipe.ends;
        let mut subject = station("subject", "AB", self.weight.force, self.weight.couple);
        text(
            &mut subject,
            "axes",
            if self.local { "local" } else { "model" },
        );
        q(&mut subject, "distance", 0., "m");
        for (key, value) in KEYS.into_iter().zip(self.weight.offset) {
            q(&mut subject, &format!("eccentricity_{key}"), value, "m");
        }
        let mut thrust = subject.clone();
        thrust.id = "thrust".into();
        thrust.fields.remove("is_weight");
        let mut loads = vec![subject, thrust];
        for (i, force) in self.witnesses.iter().enumerate() {
            loads.push(point(&format!("witness{i}"), "C", *force, [0.; 3]));
        }
        let mut data = pair(
            [a, b, [50., 60., 70.]],
            [self.pipe.y, Some([0., 0., 1.])],
            loads,
        );
        // Why: Only the subject's own pipe may refuse an edit here.
        data.records.retain(|r| r.id != "BC");
        let mut spare = row("node", "S");
        for (key, value) in KEYS.into_iter().zip(self.spare) {
            q(&mut spare, key, value, "m");
        }
        data.records.push(spare);
        Model::from_records(data).unwrap()
    }

    /// The calls to send, with the pipe and the node names after each one.
    fn script(&self) -> Option<Vec<(Value, Pipe)>> {
        let mut at = BTreeMap::from([
            ("A", self.pipe.ends[0]),
            ("B", self.pipe.ends[1]),
            ("S", self.spare),
        ]);
        let mut names = ["A", "B"];
        let mut pipe = self.pipe;
        let mut calls = Vec::new();
        for (i, edit) in self.edits.iter().enumerate() {
            let id = format!("edit{i}");
            let call = match *edit {
                Edit::Place(end, to) => {
                    at.insert(names[end], to);
                    json!({"id":id,"operation":"set_field","arguments":{"target":names[end],"record":"node","values":point_at(to,"m")}})
                }
                Edit::Aim(y) => {
                    pipe.y = Some(y);
                    let values: serde_json::Map<_, _> = KEYS
                        .into_iter()
                        .zip(y)
                        .map(|(key, v)| (format!("local_y_{key}"), json!({"value":v,"unit":"1"})))
                        .collect();
                    json!({"id":id,"operation":"set_field","arguments":{"target":"AB","record":"pipe","values":values}})
                }
                Edit::Join(end, y) => {
                    let free = ["A", "B", "S"].into_iter().find(|n| !names.contains(n))?;
                    let mut join = json!({"end":if end == 0 { "from" } else { "to" },"previous":names[end],"node":free});
                    if let Some(y) = y {
                        pipe.y = Some(y);
                        join["local_y"] = json!(y);
                    }
                    names[end] = free;
                    json!({"id":id,"operation":"reconnect_pipe_run","arguments":{"target":"AB","connection":join}})
                }
            };
            pipe.ends = names.map(|n| at[n]);
            // Why: The editor refuses these for their geometry, whatever load they carry.
            if size(pipe.chord()) < 1e-9 || (pipe.y.is_some() && pipe.valid().is_none()) {
                return None;
            }
            calls.push((call, pipe));
        }
        Some(calls)
    }
}

fn stored(model: &Model, id: &str) -> Weight {
    let r = model.get(id).unwrap();
    Weight {
        force: read(r, "force_"),
        offset: read(r, "eccentricity_"),
        couple: read(r, "moment_"),
    }
}

#[test]
fn every_edit_keeps_the_weight_and_carries_its_arm_or_changes_nothing() {
    let list = catalogue();
    let mut draw = Draw(0x9180_2f5b);
    let mut tally = BTreeMap::new();
    for number in 0..WORLDS {
        let world = world(&mut draw);
        let Some(script) = world.script() else {
            *tally.entry("geometry").or_insert(0) += 1;
            continue;
        };
        let (mut pipe, mut expected) = (world.pipe, Some(world.weight));
        let mut known = true;
        for (_, next) in &script {
            known &= pipe.valid().is_some();
            expected = expected.and_then(|w| answer(&world, pipe, *next, w, &mut draw));
            pipe = *next;
        }
        let before = world.model();
        let actor = AUTHORS[number % 2];
        let calls: Vec<_> = script.iter().map(|(call, _)| call.clone()).collect();
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let batch = json!(calls);
        if editor.check(actor, "one", &batch.to_string()).is_err() {
            let reason = reject(&mut editor, actor, &batch);
            assert!(
                reason.contains("subject") && reason.contains("AB"),
                "{world:?} {reason}"
            );
            assert!(expected.is_none() || !known, "{world:?} {reason}");
            let kind = if expected.is_none() {
                "refused, several answers"
            } else {
                "refused, one answer without local y"
            };
            *tally.entry(kind).or_insert(0) += 1;
            continue;
        }
        apply(&mut editor, actor, &batch);
        let found = stored(editor.model(), "subject");
        let Some(expected) = expected else {
            panic!("accepted {found:?} {world:?}");
        };
        assert!(
            apart_by(found, expected) < 1e-8,
            "{world:?} {found:?} {expected:?}"
        );
        assert_eq!(stored(editor.model(), "thrust"), world.weight, "{world:?}");
        *tally.entry("accepted").or_insert(0) += 1;
        if apart_by(found, world.weight) > 1e-9 {
            *tally.entry("accepted, corrected").or_insert(0) += 1;
        }

        let mut history = History::new(Editor::new(&list, before.clone(), ()).unwrap());
        for call in &calls {
            history.apply(actor, "step", &call.to_string()).unwrap();
        }
        assert_eq!(history.model().stored(), editor.model().stored());
        if calls.len() > 1 && world.local && pipe.valid().is_some() && world.pipe.valid().is_some()
        {
            let last = history.model().stored().to_owned();
            if history.travel(actor, "back", Travel::UndoStep(1)).is_err() {
                assert_eq!(history.model().stored(), last);
                *tally.entry("early undo refused").or_insert(0) += 1;
            } else {
                let model = history.model();
                let ab = model.get("AB").unwrap();
                let [a, b] = ["from_node", "to_node"]
                    .map(|key| read(model.get(ab.text(key).unwrap()).unwrap(), ""));
                let axes = triad(plus(b, a, -1.), read(ab, "local_y_"));
                let y = world.pipe.y.unwrap();
                let kept = out(axes, stored(model, "subject").force);
                let original = out(triad(world.pipe.chord(), y), world.weight.force);
                assert!(far(kept, original) < 1e-8, "{world:?}");
                *tally.entry("early undo kept the direction").or_insert(0) += 1;
                history.travel(actor, "again", Travel::Redo).unwrap();
                assert_eq!(history.model().stored(), last);
            }
        }
        while history.travel(actor, "back", Travel::Undo).is_ok() {}
        assert_eq!(history.model().stored(), before.stored());
    }
    println!("{tally:?}");
    assert!(tally["accepted, corrected"] > 50);
    assert!(tally["refused, several answers"] > 50);
    assert!(tally["early undo kept the direction"] > 2);
}
