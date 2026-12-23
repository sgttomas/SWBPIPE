//! Move many weights and compare each answer with every arm, local y and gravity axis its record allows.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use open_pipe_stress_canonical_json::model::Model;
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::Value;
use std::collections::BTreeMap;
use weights::*;

const WORLDS: usize = 1000;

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
fn axes(chord: Point, y: Point) -> [Point; 3] {
    let x = unit(chord);
    let y = unit(plus(y, x, -inner(x, y)));
    [x, y, cross(x, y)]
}
fn out(axes: [Point; 3], v: Point) -> Point {
    std::array::from_fn(|i| (0..3).map(|j| axes[j][i] * v[j]).sum())
}
fn into(axes: [Point; 3], v: Point) -> Point {
    axes.map(|a| inner(a, v))
}
fn across(axis: Point) -> [Point; 2] {
    let pick = if axis[0].abs() < 0.6 * size(axis) {
        [1., 0., 0.]
    } else {
        [0., 1., 0.]
    };
    let [_, y, z] = axes(axis, pick);
    [y, z]
}
fn round(axis: Point, angle: f64) -> Point {
    let [y, z] = across(axis);
    plus(y.map(|v| v * angle.cos()), z, angle.sin())
}

/// A deterministic sequence. The same worlds run every time.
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
}

const SPREAD: [Point; 12] = [
    [1., 0., 0.],
    [0., 1., 0.],
    [0., 0., 1.],
    [0., 0., -2.],
    [0., -1., 0.],
    [3., 4., 0.],
    [1., 2., 2.],
    [0., -1., 1.],
    [2., 0., -1.],
    [1., 1., 1.],
    [-2., 1., 0.],
    [0., 3., 4.],
];

#[derive(Clone, Copy, Debug)]
enum Motion {
    Shift(Point),
    Turn(Point, Point, f64),
    Mirror(Point, Point),
}

impl Motion {
    fn vector(self, v: Point) -> Point {
        match self {
            Motion::Shift(_) => v,
            Motion::Mirror(_, n) => plus(v, n, -2. * inner(v, n) / inner(n, n)),
            Motion::Turn(_, axis, degrees) => {
                let along = plus([0.; 3], axis, inner(v, axis) / inner(axis, axis));
                let side = plus(v, along, -1.);
                let (s, c) = degrees.to_radians().sin_cos();
                plus(plus(along, side, c), cross(unit(axis), side), s)
            }
        }
    }
    fn point(self, p: Point) -> Point {
        match self {
            Motion::Shift(by) => plus(p, by, 1.),
            Motion::Turn(o, ..) | Motion::Mirror(o, _) => plus(o, self.vector(plus(p, o, -1.)), 1.),
        }
    }
    fn wire(self) -> Value {
        match self {
            Motion::Shift(by) => shift(by),
            Motion::Turn(o, axis, angle) => rotate(o, axis, angle),
            Motion::Mirror(o, n) => mirror(o, n),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Place {
    Node,
    Run,
    Neighbour,
}

#[derive(Debug)]
struct World {
    points: [Point; 3],
    references: [Option<Point>; 2],
    place: Place,
    force: Point,
    couple: Point,
    evidence: Vec<Point>,
    motion: Motion,
}

fn world(draw: &mut Draw) -> World {
    let a = draw.of(&[[0.; 3], [1., -2., 3.]]);
    let b = plus(a, draw.of(&SPREAD), 1.);
    let c = plus(b, draw.of(&SPREAD), 2.);
    let place = [Place::Node, Place::Run, Place::Neighbour][draw.below(3)];
    let chords = [plus(b, a, -1.), plus(c, b, -1.)];
    let mut references = chords.map(|chord| loop {
        let y = draw.of(&SPREAD);
        if size(cross(y, chord)) > 0. {
            break Some(y);
        }
    });
    let member = usize::from(place == Place::Neighbour);
    let open = place != Place::Node && draw.below(2) == 0;
    let mut gravity = draw.of(&SPREAD);
    let lever = draw.of(&SPREAD);
    let (mut force, mut couple) = ([0.; 3], [0.; 3]);
    let acts = draw.below(4);
    if acts != 0 {
        couple = if draw.below(4) == 0 {
            lever
        } else {
            cross(lever, gravity)
        };
    }
    if acts != 1 {
        force = gravity;
    }
    if open {
        references[member] = None;
        gravity = draw.of(&SPREAD);
    } else if place != Place::Node {
        let frame = axes(chords[member], references[member].unwrap());
        (force, couple) = (into(frame, force), into(frame, couple));
    }
    let evidence = match draw.below(6) {
        0 => vec![],
        1 => vec![gravity, draw.of(&SPREAD)],
        2 => vec![gravity, gravity.map(|v| -3. * v)],
        _ => vec![gravity],
    };
    let mut special = SPREAD.to_vec();
    for v in [chords[0], chords[1], gravity, lever] {
        special.extend([v, v, v]);
    }
    let frame = axes(
        chords[member],
        references[member].unwrap_or(across(chords[member])[0]),
    );
    let shown = if place == Place::Node {
        couple
    } else {
        out(frame, couple)
    };
    if size(shown) > 0. {
        special.extend([shown; 3]);
    }
    let origin = draw.of(&[[0.; 3], a, b, c]);
    let motion = match draw.below(3) {
        0 => {
            let by = [
                draw.of(&SPREAD),
                chords[1].map(|v| v * 0.5),
                chords[1].map(|v| v * 2.),
            ];
            Motion::Shift(draw.of(&by))
        }
        1 => {
            let angle = [90., 180., 180., -90., 37., 360.][draw.below(6)];
            Motion::Turn(origin, draw.of(&special), angle)
        }
        _ => Motion::Mirror(origin, draw.of(&special)),
    };
    World {
        points: [a, b, c],
        references,
        place,
        force,
        couple,
        evidence,
        motion,
    }
}

impl World {
    fn chords(&self) -> (Point, Point) {
        let [a, b, c] = self.points;
        if self.place == Place::Neighbour {
            (plus(c, b, -1.), plus(c, self.motion.point(b), -1.))
        } else {
            let chord = plus(b, a, -1.);
            (chord, self.motion.vector(chord))
        }
    }

    /// Local y may lean along the pipe. Include the rolls that put the couple across the evidence.
    fn possible_references(&self, gravity: Option<Point>) -> Vec<Point> {
        let member = usize::from(self.place == Place::Neighbour);
        if self.place == Place::Node {
            return vec![[0., 1., 0.]];
        }
        if let Some(y) = self.references[member] {
            return vec![y];
        }
        let (chord, next) = self.chords();
        // Why: A local y between the old and new chords reverses the frame when the neighbour moves.
        let swept = (inner(unit(chord), unit(next)).clamp(-1., 1.).acos() / 2.).tan();
        let mut leans = vec![0., -0.7, 1.9];
        if swept > 1e-6 {
            leans.extend([1. / swept, -1. / swept]);
        }
        let step = std::f64::consts::TAU / 24.;
        let mut angles: Vec<_> = (0..24).map(|i| 0.13 + f64::from(i) * step).collect();
        if let Some(g) = gravity.filter(|_| size(self.couple) > 0.) {
            let slope = |t: f64| inner(out(axes(chord, round(chord, t)), self.couple), g);
            // Why: A single possible roll touches zero without a change of sign.
            let quarter = std::f64::consts::FRAC_PI_2;
            let middle = (slope(0.) + slope(2. * quarter)) / 2.;
            let peak = (slope(quarter) - middle).atan2(slope(0.) - middle);
            angles.extend([peak, peak + 2. * quarter]);
            for i in 0..24 {
                let (mut low, mut high) =
                    (0.13 + f64::from(i) * step, 0.13 + f64::from(i + 1) * step);
                if slope(low) * slope(high) < 0. {
                    for _ in 0..60 {
                        let middle = (low + high) / 2.;
                        if slope(low) * slope(middle) <= 0. {
                            high = middle;
                        } else {
                            low = middle;
                        }
                    }
                    angles.push(low);
                }
            }
        }
        let mut found = Vec::new();
        for angle in angles {
            for lean in leans.iter().copied() {
                found.push(plus(round(chord, angle), unit(chord), lean));
            }
        }
        found
    }

    fn answers(&self) -> Vec<(Point, Point)> {
        let common = self
            .evidence
            .first()
            .copied()
            .filter(|g| self.evidence.iter().all(|h| size(cross(*g, *h)) < 1e-9));
        let own = size(self.force) > 0.;
        let (chord, next) = self.chords();
        let choices = self.possible_references(if own { None } else { common });
        let place = |y| {
            if self.place == Place::Node {
                axes([1., 0., 0.], y)
            } else {
                axes(chord, y)
            }
        };
        let known = |y| {
            let moment = out(place(y), self.couple);
            let axis = if own {
                Some(out(place(y), self.force))
            } else {
                common
            };
            axis.map(unit)
                .filter(|g| inner(*g, moment).abs() < 1e-9 * size(moment))
        };
        let paired = choices.iter().any(|y| known(*y).is_some());
        let mut answers = Vec::new();
        for y in choices {
            let before = place(y);
            let after = match self.place {
                Place::Node => before,
                Place::Run => axes(next, self.motion.vector(y)),
                Place::Neighbour => axes(next, y),
            };
            let force = into(after, out(before, self.force));
            let moment = out(before, self.couple);
            if size(moment) == 0. {
                answers.push((force, [0.; 3]));
                continue;
            }
            let gravities = match known(y) {
                Some(g) => vec![g],
                None if paired => continue,
                None => (0..12)
                    .map(|i| round(moment, 0.29 + 0.5 * f64::from(i)))
                    .collect(),
            };
            for g in gravities {
                for height in [-1.3, 0., 0.8] {
                    // Why: Gravity crossed with the couple is the only arm component that made the couple.
                    let arm = plus(cross(g, moment), g, height);
                    assert!(size(plus(cross(arm, g), moment, -1.)) < 1e-9 * (1. + size(moment)));
                    let arm = if self.place == Place::Neighbour {
                        out(after, into(before, arm))
                    } else {
                        self.motion.vector(arm)
                    };
                    answers.push((force, into(after, cross(arm, g))));
                }
            }
        }
        answers
    }

    fn model(&self) -> Model {
        let mut subject = match self.place {
            Place::Node => point("subject", "B", self.force, self.couple),
            Place::Run => station("subject", "AB", self.force, self.couple),
            Place::Neighbour => station("subject", "BC", self.force, self.couple),
        };
        if self.place != Place::Node {
            // Why: Keep the station inside the shortest pipe after every move.
            beam::q(&mut subject, "distance", 0., "m");
        }
        let mut loads = vec![subject];
        for (i, g) in self.evidence.iter().enumerate() {
            loads.push(point(&format!("witness{i}"), "A", *g, [0.; 3]));
        }
        Model::from_records(pair(self.points, self.references, loads)).unwrap()
    }
}

fn apart(a: (Point, Point), b: (Point, Point)) -> f64 {
    size(plus(a.0, b.0, -1.)).max(size(plus(a.1, b.1, -1.)))
}

#[test]
fn every_accepted_turn_matches_all_possible_records_and_every_refusal_has_two_answers() {
    let list = catalogue();
    let mut draw = Draw(0x5eed_914a);
    let mut counts = BTreeMap::new();
    let mut skipped = 0;
    for number in 0..WORLDS {
        let world = world(&mut draw);
        let (_, next) = world.chords();
        let far = plus(world.points[2], world.motion.point(world.points[1]), -1.);
        let reference = world.references[1];
        // Why: These moves collapse a pipe or point its entered local y along it.
        if size(next) < 1e-9
            || size(far) < 1e-9
            || reference.is_some_and(|y| size(cross(unit(far), y)) < 1e-9)
        {
            skipped += 1;
            continue;
        }
        let before = world.model();
        let answers = world.answers();
        let scale = 1. + size(world.force).max(size(world.couple));
        let modes: &[bool] = if world.place == Place::Neighbour {
            &[false]
        } else {
            &[false, true]
        };
        for &copy in modes {
            let actor = AUTHORS[number % 2];
            let request = step(world.motion.wire(), copy);
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            let allowed = editor.check(actor, "one", &request.to_string());
            let accepted = allowed.is_ok();
            if let Err(reason) = &allowed {
                assert_eq!(&reject(&mut editor, actor, &request), reason);
                assert!(
                    reason.contains("eight") && reason.contains("subject"),
                    "{reason}"
                );
                assert!(
                    answers.iter().any(|a| apart(*a, answers[0]) > 1e-6 * scale),
                    "{number} {world:?}: {reason} {:?}",
                    answers[0]
                );
            } else {
                apply(&mut editor, actor, &request);
                let id = if copy { "AB2:subject" } else { "subject" };
                let load = editor.model().get(id).unwrap();
                let stored = (read(load, "force_"), read(load, "moment_"));
                for answer in &answers {
                    assert!(
                        apart(stored, *answer) < 1e-9 * scale,
                        "{number} {world:?}: {stored:?} {answer:?}"
                    );
                }
            }
            let member = usize::from(world.place == Place::Neighbour);
            let known = world.place == Place::Node || world.references[member].is_some();
            *counts.entry((world.place, known, accepted)).or_insert(0) += 1;
        }
    }
    println!("{skipped} skipped, (place, known frame, accepted) {counts:?}");
    assert_eq!(counts.len(), 10);
    assert!(counts.values().all(|n| *n >= 40), "{counts:?}");
}
