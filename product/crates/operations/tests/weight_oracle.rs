//! Move many weights and compare each answer with every arm, local y and gravity axis its record allows.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use open_pipe_stress_canonical_json::model::{Author, Datum, Model, Record};
use open_pipe_stress_frame_kernel::FrameOrientation;
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
use requests::*;
use serde_json::Value;
use std::collections::BTreeMap;
use weights::*;

const WORLDS: usize = 600;
const FAR: f64 = 4194304.;
// Why: The editor treats two directions closer than this fixed angle as one.
const ANGLE: f64 = 64. * f64::EPSILON;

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
    let z = unit(cross(x, y));
    [x, cross(z, x), z]
}
fn solver(chord: Point, y: Point) -> Option<[Point; 3]> {
    FrameOrientation::from_x_axis_and_y_reference(chord, y)
        .ok()
        .map(|f| f.local_axes)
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
    beside: Option<Point>,
    other: Option<Other>,
    // Why: The neighbour then joins both nodes of the run and moves with it.
    bridge: bool,
    motion: Motion,
    unit: (&'static str, f64),
    loose: bool,
}

#[derive(Clone, Copy, Debug)]
enum Other {
    Local {
        force: Point,
        chord: Point,
        invalid: bool,
    },
    Unconverted(Point),
}

struct Answers {
    forces: Vec<(Point, Point)>,
    // Why: Each moment comes with its change per metre of arm along gravity.
    moments: Vec<(Point, Point)>,
    requested: [Point; 3],
}

fn world(draw: &mut Draw) -> World {
    let a = draw.of(&[[0.; 3], [1., -2., 3.]]);
    let b = plus(a, draw.of(&SPREAD), 1.);
    let place = [Place::Node, Place::Run, Place::Neighbour][draw.below(3)];
    let bridge = place == Place::Neighbour && draw.below(3) == 0;
    let c = if bridge {
        a
    } else {
        plus(b, draw.of(&SPREAD), 2.)
    };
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
    let beside = (place != Place::Node && draw.below(3) == 0).then(|| {
        let side = cross(draw.of(&SPREAD), couple);
        if size(side) > 0. && draw.below(4) != 0 {
            side
        } else {
            draw.of(&SPREAD)
        }
    });
    let evidence = match draw.below(6) {
        0 => vec![],
        1 => vec![gravity, draw.of(&SPREAD)],
        2 => vec![gravity, gravity.map(|v| -3. * v)],
        3 if beside.is_some() => vec![],
        _ => vec![gravity],
    };
    let other = match draw.below(12) {
        0 => Some(Other::Unconverted(SPREAD[1 + draw.below(2)])),
        kind @ 1..=3 => Some(Other::Local {
            force: draw.of(&SPREAD),
            chord: draw.of(&SPREAD),
            invalid: kind == 1,
        }),
        _ => None,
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
    let motion = if draw.below(8) == 0 {
        let nudge = |v, by: Point| plus(v, unit(by), 1e-8 * size(v));
        match motion {
            Motion::Turn(o, axis, angle) => Motion::Turn(o, nudge(axis, draw.of(&SPREAD)), angle),
            Motion::Mirror(o, n) => Motion::Mirror(o, nudge(n, draw.of(&SPREAD))),
            shift => shift,
        }
    } else {
        motion
    };
    World {
        points: [a, b, c],
        references,
        place,
        force,
        couple,
        evidence,
        beside,
        other,
        bridge,
        motion,
        unit: [("m", 1.), ("mm", 1000.)][draw.below(2)],
        loose: draw.below(2) == 0,
    }
}

fn fine(draw: &mut Draw) -> World {
    let mut world = world(draw);
    let near = draw.below(3) != 0;
    while world.bridge || (near && world.place != Place::Neighbour) {
        world = self::world(draw);
    }
    if draw.below(2) == 0 {
        world.couple = [0.; 3];
    }
    let step = [1. / 67108864., 1. / 4096.][draw.below(2)];
    let axis = SPREAD[draw.below(3)];
    let mut small = |across: bool| {
        let v: Point = std::array::from_fn(|_| (draw.below(9) as f64 - 4.) * step);
        plus(v, axis, if across { -inner(v, axis) } else { 0. })
    };
    let [a, b, _] = world.points;
    let member = usize::from(world.place == Place::Neighbour);
    let short = plus(small(true), axis, 0.5);
    if member == 1 {
        world.points[2] = plus(b, short, 1.);
    } else {
        world.points[1] = plus(a, short, 1.);
        world.points[2] = plus(world.points[1], short, 3.);
        world.references[1] = Some(across(short)[0]);
    }
    world.motion = Motion::Shift(small(false));
    world.unit = ("m", 1.);
    if world.references[member].is_some() {
        world.references[member] = Some(axis);
    }
    world
}

const REMOTE: [Point; 7] = [
    [1e15, 5e14, 0.],
    [-1e15, 0., 1e15],
    [1e12, -1e12, 0.],
    [34359738368., 0.3, 0.],
    [0., 34359738368., 1e10],
    [1e7, 4e6 + 0.3, 0.7],
    [8e6 + 0.1, -9e6, 0.],
];

fn remote(draw: &mut Draw) -> World {
    let mut world = world(draw);
    while world.place == Place::Node || (world.place == Place::Neighbour && !world.bridge) {
        world = self::world(draw);
    }
    let a = draw.of(&[[0.; 3], [0.1, 0.7, 0.], [1e7 + 0.1, 5e6, 30.]]);
    let short = draw.of(&[
        [0.2, 0.2, 0.],
        [0.2, 0.1, 0.],
        [1., 1.01e-6, 0.],
        [1., 0.99e-6, 0.],
        [0.3, -0.7, 0.],
        [30., 40., 0.],
    ]);
    world.points = [a, plus(a, short, 1.), a];
    if !world.bridge {
        world.points[2] = plus(a, short, 7.);
    }
    world.references = world.references.map(|y| y.map(|_| [0., 0., 1.]));
    if world.place == Place::Run {
        world.references[1] = None;
    }
    world.motion = Motion::Shift(draw.of(&REMOTE));
    world.unit = ("m", 1.);
    world
}

impl World {
    fn chords(&self) -> (Point, Point) {
        let [a, b, c] = self.points;
        if self.bridge {
            let chord = plus(c, b, -1.);
            (chord, self.motion.vector(chord))
        } else if self.place == Place::Neighbour {
            (plus(c, b, -1.), plus(c, self.motion.point(b), -1.))
        } else {
            let chord = plus(b, a, -1.);
            (chord, self.motion.vector(chord))
        }
    }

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
        let (x, moved) = (unit(chord), unit(next));
        let mut leans = vec![0., -0.7, 1.9];
        for line in [moved, moved.map(|v| -v)] {
            if plus(line, x, -1.).iter().any(|v| v.abs() > ANGLE) {
                let swept = (size(cross(x, line)).atan2(inner(x, line)) / 2.).tan();
                leans.extend([1. / swept, -1. / swept]);
            }
        }
        let step = std::f64::consts::TAU / 24.;
        let mut angles: Vec<_> = (0..24).map(|i| 0.13 + f64::from(i) * step).collect();
        let turns = [Some(self.couple), self.beside];
        for (index, v) in turns.into_iter().flatten().enumerate() {
            let Some(g) = gravity.filter(|_| size(v) > 0.) else {
                continue;
            };
            let slope = |t: f64| inner(out(axes(chord, round(chord, t)), v), g);
            // Why: A single possible roll touches zero without a change of sign.
            let quarter = std::f64::consts::FRAC_PI_2;
            let middle = (slope(0.) + slope(2. * quarter)) / 2.;
            let peak = (slope(quarter) - middle).atan2(slope(0.) - middle);
            angles.extend([peak, peak + 2. * quarter]);
            if index > 0 {
                continue;
            }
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

    fn requested(&self, y: Point) -> [Point; 3] {
        let (chord, next) = self.chords();
        match self.place {
            Place::Node => axes([1., 0., 0.], y),
            Place::Run => {
                let [x, side, _] = axes(chord, y);
                let [x, side] = [x, side].map(|v| self.motion.vector(v));
                [x, side, cross(x, side)]
            }
            Place::Neighbour => axes(next, y),
        }
    }

    fn answers(&self) -> Answers {
        let agreed = |axes: &[Point]| {
            axes.iter()
                .all(|h| size(cross(unit(axes[0]), unit(*h))) < 1e-9)
        };
        let own = size(self.force) > 0.;
        let chord = self.chords().0;
        let mut resolved = self.evidence.clone();
        let mut cone = None;
        match self.other {
            Some(Other::Unconverted(axis)) => resolved.push(axis),
            Some(Other::Local { force, chord, .. }) => {
                cone = Some((unit(chord), unit(force)[0].abs()));
            }
            None => {}
        }
        let choices = self.possible_references(resolved.first().copied().filter(|_| !own));
        let place = |y| {
            if self.place == Place::Node {
                axes([1., 0., 0.], y)
            } else {
                axes(chord, y)
            }
        };
        let known = |y| -> Vec<Point> {
            let moment = out(place(y), self.couple);
            let mut lines = vec![];
            if own {
                lines.push(out(place(y), self.force));
            } else {
                lines.extend(&resolved);
                lines.extend(self.beside.map(|v| out(place(y), v)));
            }
            let cone = cone.filter(|_| !own);
            let Some(first) = lines.first() else {
                return cone.map_or(vec![], |(axis, along)| across_cone(moment, axis, along));
            };
            let g = unit(*first);
            let fits = agreed(&lines)
                && inner(g, moment).abs() <= 1e-9 * size(moment)
                && cone.is_none_or(|(c, along)| (inner(g, c).abs() - along).abs() < 1e-9);
            if fits {
                vec![g]
            } else {
                vec![]
            }
        };
        let paired = choices.iter().any(|y| !known(*y).is_empty());
        let mut answers = Answers {
            forces: vec![],
            moments: vec![],
            requested: self.requested(choices[0]),
        };
        for y in choices {
            let before = place(y);
            let after = self.requested(y);
            let keep = |v| into(after, out(before, v));
            answers
                .forces
                .push((keep(self.force), keep(self.beside.unwrap_or_default())));
            let moment = out(before, self.couple);
            if size(moment) == 0. {
                answers.moments.push(([0.; 3], [0.; 3]));
                continue;
            }
            let mut gravities = known(y);
            if gravities.is_empty() {
                if paired {
                    continue;
                }
                gravities = (0..12)
                    .map(|i| round(moment, 0.29 + 0.5 * f64::from(i)))
                    .collect();
            }
            let carry = |v| {
                if self.place == Place::Neighbour {
                    out(after, into(before, v))
                } else {
                    self.motion.vector(v)
                }
            };
            for g in gravities {
                // Why: Gravity crossed with the couple is the only arm component that made the couple.
                let arm = cross(g, moment);
                assert!(size(plus(cross(arm, g), moment, -1.)) < 1e-9 * (1. + size(moment)));
                let moved = into(after, cross(carry(arm), g));
                answers.moments.push((moved, cross(carry(g), g)));
            }
        }
        answers
    }

    fn possible(&self) -> bool {
        let [a, b, c] = self.points;
        let [m, n] = [a, b].map(|p| self.motion.point(p));
        let last = if self.bridge { self.motion.point(c) } else { c };
        let pipes = [
            (plus(b, a, -1.), plus(n, m, -1.)),
            (plus(c, b, -1.), plus(last, n, -1.)),
        ];
        pipes
            .into_iter()
            .zip(self.references)
            .enumerate()
            .all(|(i, ((old, new), y))| {
                let moved = |y| if i == 0 { self.motion.vector(y) } else { y };
                size(old) > 1e-9
                    && size(new) > 1e-6
                    && y.is_none_or(|y| solver(old, y).is_some() && solver(new, moved(y)).is_some())
            })
    }

    fn at(&self, offset: Point) -> World {
        let motion = match self.motion {
            Motion::Turn(o, axis, angle) => Motion::Turn(plus(o, offset, 1.), axis, angle),
            Motion::Mirror(o, n) => Motion::Mirror(plus(o, offset, 1.), n),
            shift => shift,
        };
        World {
            points: self.points.map(|p| plus(p, offset, 1.)),
            motion,
            evidence: self.evidence.clone(),
            ..*self
        }
    }

    fn exact(&self, offset: Point) -> bool {
        let pivot = match self.motion {
            Motion::Shift(_) => [0.; 3],
            Motion::Turn(o, ..) | Motion::Mirror(o, _) => o,
        };
        self.points.into_iter().chain([pivot]).all(|p| {
            (0..3).all(|i| {
                let stored = (p[i] + offset[i]) * self.unit.1;
                stored - offset[i] * self.unit.1 == p[i] * self.unit.1
                    && stored / self.unit.1 == p[i] + offset[i]
            })
        })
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
        if let Some(force) = self.beside {
            let pipe = if self.place == Place::Run { "AB" } else { "BC" };
            loads.push(line("beside", pipe, force));
        }
        let mut elsewhere = apart([1., 0., 0.], None);
        match self.other {
            Some(Other::Local {
                force,
                chord,
                invalid,
            }) => {
                elsewhere = apart(chord, invalid.then_some(chord));
                loads.push(line("other", "DE", force));
            }
            Some(Other::Unconverted(axis)) => {
                let mut lost = point("other", "D", [0.; 3], [0.; 3]);
                beam::q(&mut lost, "force_x", 0., "kN");
                let key = if axis[1] != 0. { "force_y" } else { "force_z" };
                beam::q(&mut lost, key, -5e-324, "N");
                loads.push(lost);
            }
            None => {}
        }
        let mut loose = [
            line("loose-line", "AB", [0., 1., 0.]),
            station("loose-point", "AB", [0., 1., 0.], [0., 0., 1.]),
        ];
        for r in &mut loose {
            r.fields.remove("element");
        }
        if self.loose {
            loads.extend(loose.clone());
        }
        let mut data = pair(self.points, self.references, loads);
        if self.bridge {
            beam::text(beam::get(&mut data, "BC"), "to_node", "A");
        }
        data.records.extend(elsewhere);
        if !self.loose {
            data.records.extend(loose);
        }
        for node in data.records.iter_mut().filter(|r| r.kind == "node") {
            for (key, value) in KEYS.into_iter().zip(read(node, "")) {
                beam::q(node, key, value * self.unit.1, self.unit.0);
            }
        }
        Model::from_records(data).unwrap()
    }
}

struct Moved {
    values: [Point; 3],
    before: Option<Point>,
    chord: Option<Point>,
    reference: Option<Point>,
    unchanged: bool,
}

fn across_cone(moment: Point, axis: Point, along: f64) -> Vec<Point> {
    let [y, z] = across(moment);
    let (a, b) = (inner(axis, y), inner(axis, z));
    let reach = a.hypot(b);
    if reach < 1e-9 {
        let any = (0..12).map(|i| round(moment, 0.29 + 0.5 * f64::from(i)));
        return any.filter(|_| along < 1e-9).collect();
    }
    if along > reach + 1e-9 {
        return vec![];
    }
    let part = (along / reach).min(1.).acos();
    [part, -part]
        .map(|t| round(moment, b.atan2(a) + t))
        .to_vec()
}

fn attempt(list: &Catalogue, world: &World, actor: Author, copy: bool) -> Result<Moved, String> {
    let before = world.model();
    let request = step(world.motion.wire(), copy);
    let mut editor = Editor::new(list, before.clone(), ()).unwrap();
    if editor.check(actor, "one", &request.to_string()).is_err() {
        return Err(reject(&mut editor, actor, &request));
    }
    apply(&mut editor, actor, &request);
    let after = editor.model();
    for id in ["loose-line", "loose-point"] {
        assert_eq!(after.get(id), before.get(id));
    }
    let named = |id: &str| if copy { format!("AB2:{id}") } else { id.into() };
    let load = after.get(&named("subject")).unwrap();
    let beside = after.get(&named("beside"));
    let member = load.text("element").map(|id| after.get(id).unwrap());
    let chord = |model: &Model, r: &Record| {
        // Why: The solver converts each coordinate to metres before it takes the chord.
        let metre = if world.unit.0 == "mm" { 0.001 } else { 1. };
        let end = |key| read(model.get(r.text(key).unwrap()).unwrap(), "").map(|v| v * metre);
        plus(end("to_node"), end("from_node"), -1.)
    };
    let stored = member.map(|r| chord(after, r));
    let subject = before.get("subject").unwrap().text("element");
    let old = subject.map(|id| chord(&before, before.get(id).unwrap()));
    let reference = member
        .filter(|r| matches!(r.entered("local_y_x"), Some(Datum::Quantity(_))))
        .map(|r| read(r, "local_y_"));
    Ok(Moved {
        values: [
            read(load, "force_"),
            beside.map_or([0.; 3], |r| read(r, "")),
            read(load, "moment_"),
        ],
        before: old,
        chord: stored,
        reference,
        unchanged: world.place == Place::Neighbour && stored == old,
    })
}

fn far(a: Point, b: Point) -> f64 {
    size(plus(a, b, -1.))
}

fn turned(a: Point, b: Point) -> f64 {
    size(cross(a, b)).atan2(inner(a, b))
}

fn verify(world: &World, answers: &Answers, result: &Moved, scale: f64) {
    let entered = [world.force, world.beside.unwrap_or_default(), world.couple];
    if result.unchanged {
        assert_eq!(result.values, entered, "{world:?}");
        return;
    }
    for (moment, change) in &answers.moments {
        assert!(size(*change) < 1e-12, "{world:?} {moment:?} {change:?}");
    }
    let member = usize::from(world.place == Place::Neighbour);
    if let (Some(chord), Some(y), Some(before)) = (result.chord, result.reference, result.before) {
        // Why: The solver frame of the stored nodes must still point every force the original way.
        let old = solver(before, world.references[member].unwrap()).unwrap();
        let new = solver(chord, y).unwrap();
        for (before, after) in entered.into_iter().zip(result.values).take(2) {
            let error = far(out(old, before), out(new, after));
            assert!(error < 1e-10 * scale, "{world:?} {error}");
        }
        for (moment, _) in &answers.moments {
            let error = far(out(new, result.values[2]), out(answers.requested, *moment));
            assert!(error < 1e-9 * scale, "{world:?} {error}");
        }
        return;
    }
    let acts = entered.into_iter().any(|v| size(v) > 0.);
    if let Some(chord) = result.chord.filter(|_| acts) {
        let angle = turned(world.chords().1, chord);
        assert!(angle <= 1e-6 * (1. + 1e-6), "{world:?} {angle}");
    }
    for answer in &answers.forces {
        let error = far(result.values[0], answer.0).max(far(result.values[1], answer.1));
        assert!(error < 1e-9 * scale, "{world:?} {answer:?}");
    }
    for (moment, _) in &answers.moments {
        let error = far(result.values[2], *moment);
        assert!(error < 1e-9 * scale, "{world:?} {moment:?}");
    }
}

#[test]
fn every_turn_matches_all_possible_records_wherever_the_model_sits() {
    let list = catalogue();
    let mut draw = Draw(0x5eed_914a);
    let mut accepted = BTreeMap::new();
    let mut refused = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    let mut skipped = 0;
    for number in 0..WORLDS {
        let (class, world) = match number % 5 {
            0 => ("small", fine(&mut draw)),
            1 => ("remote", remote(&mut draw)),
            _ => ("general", world(&mut draw)),
        };
        let mut offset = std::array::from_fn(|_| [0., FAR, -FAR, 2. * FAR][draw.below(4)]);
        offset[0] += FAR;
        let huge = draw.below(6) == 0;
        if huge {
            offset = std::array::from_fn(|_| [0., 1e15, -5e14][draw.below(3)]);
        }
        let distant = Some(world.at(offset))
            .filter(|w| class != "remote" && world.exact(offset) && (huge || w.possible()));
        if !world.possible() {
            skipped += 1;
            continue;
        }
        let answers = world.answers();
        let entered = [world.force, world.beside.unwrap_or_default(), world.couple];
        let scale = 1. + entered.into_iter().map(size).fold(0., f64::max);
        let (force, beside) = answers.forces[0];
        let moment = answers.moments[0].0;
        let varies = |a: Point, b: Point| far(a, b) > 1e-12 * scale;
        let several = answers
            .forces
            .iter()
            .any(|a| varies(a.0, force) || varies(a.1, beside))
            || answers
                .moments
                .iter()
                .any(|a| varies(a.0, moment) || size(a.1) > ANGLE / 2.);
        let member = usize::from(world.place == Place::Neighbour);
        let known = world.place == Place::Node || world.references[member].is_some();
        let modes: &[bool] = if world.place == Place::Neighbour {
            &[false]
        } else {
            &[false, true]
        };
        for &copy in modes {
            let actor = AUTHORS[number % 2];
            let near = attempt(&list, &world, actor, copy);
            match &near {
                Ok(result) => {
                    verify(&world, &answers, result, scale);
                    *accepted.entry((class, world.place, known)).or_insert(0) += 1;
                }
                Err(reason) => {
                    let cause = if reason.contains("origin") {
                        let [a, b] = [0, 1].map(|i| world.motion.point(world.points[i]));
                        assert!(!known && class == "remote");
                        assert!(
                            turned(plus(b, a, -1.), plus(world.points[1], world.points[0], -1.))
                                > 0.99e-6
                        );
                        "coordinates cannot hold the move"
                    } else if !reason.contains("eight") {
                        assert_eq!(class, "remote", "{world:?}: {reason}");
                        "invalid geometry after rounding"
                    } else if several {
                        "several answers"
                    } else {
                        assert!(size(world.couple) > 0., "{world:?}: {reason}");
                        match world.other {
                            Some(Other::Unconverted(_)) => "single answer, unconverted weight",
                            Some(Other::Local { invalid: true, .. }) => {
                                "single answer, invalid local y elsewhere"
                            }
                            Some(_) => "single answer, no local y elsewhere",
                            None => {
                                assert!(!known, "{world:?}: {reason}");
                                "single answer, no local y on the couple's pipe"
                            }
                        }
                    };
                    *refused.entry(cause).or_insert(0) += 1;
                }
            }
            let Some(distant) = &distant else {
                continue;
            };
            let away = attempt(&list, distant, actor, copy);
            let kind = match (&near, &away) {
                (Ok(near), Ok(away)) => {
                    verify(distant, &answers, away, scale);
                    let same = near.chord == away.chord;
                    if same || !huge {
                        let allowed = if same { 1e-12 } else { 1e-7 };
                        for (a, b) in near.values.into_iter().zip(away.values) {
                            assert!(far(a, b) <= allowed * scale, "{world:?} {a:?} {b:?}");
                        }
                    }
                    if same {
                        "accepted, same stored chord"
                    } else {
                        "accepted, rounded"
                    }
                }
                (Err(reason), Err(other)) => {
                    assert!(huge || reason == other, "{world:?} {reason} {other}");
                    "both refused"
                }
                (Err(_), Ok(away)) => {
                    // Why: The distant coordinates did not change at all.
                    assert!(away.unchanged, "{world:?}");
                    "refused near, unchanged far"
                }
                (Ok(_), Err(reason)) => {
                    assert!(huge, "{world:?} {reason}");
                    assert!(
                        reason.contains("origin") || !reason.contains("Cannot transform weight")
                    );
                    "accepted near, coordinates cannot hold it far"
                }
            };
            *pairs.entry(kind).or_insert(0) += 1;
        }
    }
    println!("skipped {skipped}\naccepted {accepted:?}\nrefused {refused:?}\npairs {pairs:?}");
    for class in [
        ("general", Place::Node, true),
        ("general", Place::Run, true),
        ("general", Place::Run, false),
        ("general", Place::Neighbour, true),
        ("general", Place::Neighbour, false),
        ("small", Place::Neighbour, true),
        ("remote", Place::Run, false),
        ("remote", Place::Neighbour, false),
    ] {
        assert!(accepted[&class] >= 5, "{class:?}");
    }
    assert!(refused["several answers"] > 100);
    assert!(refused["coordinates cannot hold the move"] > 10);
    assert!(pairs["accepted, same stored chord"] > 100);
}
