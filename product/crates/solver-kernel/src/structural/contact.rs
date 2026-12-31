//! Relative frame refinement, with a common translation only where equilibrium determines it.
//! Use the original frame contributions and the selected factor. In particular,
//! summing a small diagonal into a stiff neighbour must not lose it again when
//! computing the correction.

use super::{
    checked_value, sum_range, ExactAccumulator, StiffnessContribution, StructuralError, TranslationBalance,
};
use crate::load_ledger::AssembledForce;
use crate::{element_dof_map, FrameElement, FrameNode, DOF_PER_NODE, ELEMENT_DOF};

// Why: a point load can move one bit across lift-off while the rounded tip still coincides with the seat.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EndBalance {
    pub(crate) dof: usize,
    pub(crate) ground: f64,
    pub(crate) reaction: f64,
    pub(crate) opening: f64,
    pub(crate) released: f64,
    pub(crate) bearing: bool,
    pub(crate) defer_opening: bool,
}

fn work_product(factors: &[f64], lengths: &[&super::Expansion]) -> Option<super::Expansion> {
    let mut value = super::Expansion::default();
    value.add(1.0).ok()?;
    for parts in factors
        .iter()
        .map(std::slice::from_ref)
        .chain(lengths.iter().map(|x| x.terms.as_slice()))
    {
        let mut next = super::Expansion::default();
        for term in value.terms {
            for &x in parts {
                next.add_product(term, x, 0).ok()?;
            }
        }
        value = next;
    }
    Some(value)
}

fn add_work(sum: &mut ExactAccumulator, factors: &[f64], lengths: &[&super::Expansion]) -> Option<()> {
    for term in work_product(factors, lengths)?.terms {
        sum.add(term).ok()?;
    }
    Some(())
}

// Why: projecting a force to binary64 before dividing can put a displacement on the wrong side of a midpoint.
fn work_quotient(load: &ExactAccumulator, stiffness: &super::Expansion) -> Option<f64> {
    let k = checked_value(stiffness.round().ok()?).ok()?;
    if k <= 0.0 {
        return None;
    }
    if load.is_zero() {
        return Some(0.0);
    }
    let seed = checked_value(load.round().ok()?).ok()?;
    if seed == 0.0 {
        return None;
    }
    let mut x = super::checked_quotient(seed, k).ok()?;
    // Why: For each checked normal rounding, the exact input differs by at most u = 2^-53
    // times the rounded magnitude. Rounding both operands and dividing puts the exact
    // quotient divided by x in [a, b] = [(1-u)²/(1+u), (1+u)²/(1-u)]. Adjacent spacings
    // toward the quotient are at least u*a*|x|. Since max(b-1, 1-a) < 3.5*u*a, rounding
    // to a fourth neighbour is impossible. Test the seed and up to three neighbours.
    for _ in 0..4 {
        let mut residual = load.clone();
        for &term in &stiffness.terms {
            residual.add_product(-term, x).ok()?;
        }
        let side = residual.signum();
        if side == 0 {
            return Some(x);
        }
        let y = checked_value(if side > 0 { x.next_up() } else { x.next_down() }).ok()?;
        for &term in &stiffness.terms {
            residual
                .add_product(super::checked_quotient(term, 2.0).ok()?, x - y)
                .ok()?;
        }
        if residual.signum() == -side || (residual.is_zero() && x.to_bits() & 1 == 0) {
            return Some(x);
        }
        x = y;
    }
    None
}

impl EndBalance {
    // Why: a cubic virtual displacement cancels unknown forces at every interior station of a uniform run.
    pub(crate) fn bending(
        frames: &[FrameElement],
        restraints: &[usize],
        prescribed: &[(usize, f64)],
        load: &AssembledForce,
        dof: usize,
        ground: f64,
        positive: bool,
        repeated_motion: bool,
    ) -> Option<Self> {
        let tip = dof / DOF_PER_NODE;
        let first = frames.first()?;
        let section = first.section;
        if section.beam_theory != crate::BeamTheory::EulerBernoulli
            || section.second_moment_y != section.second_moment_z
        {
            return None;
        }
        let axis = (0..3).find(|&i| first.node_i.coordinates[i] != first.node_j.coordinates[i])?;
        let component = dof % 3;
        if axis == component {
            return None;
        }
        let rotate = dof % DOF_PER_NODE >= 3;
        let transverse = if rotate { 3 - axis - component } else { component };
        let rotation = 3 - axis - transverse;
        let z = |n: usize| n * DOF_PER_NODE + transverse;
        let r = |n: usize| n * DOF_PER_NODE + 3 + rotation;
        let mut nodes = vec![None; load.len() / DOF_PER_NODE];
        let mut degree = vec![0; nodes.len()];
        let mut fixed = vec![false; load.len()];
        for &d in restraints {
            *fixed.get_mut(d)? = true;
        }
        for frame in frames {
            if frame.section != section {
                return None;
            }
            for node in [frame.node_i, frame.node_j] {
                if (0..3).any(|i| i != axis && node.coordinates[i] != first.node_i.coordinates[i]) {
                    return None;
                }
                let x = node.coordinates[axis];
                let slot = nodes.get_mut(node.index)?;
                if slot.replace(x).is_some_and(|v| v != x) {
                    return None;
                }
                degree[node.index] += 1;
            }
        }
        if *degree.get(tip)? != 1 || fixed[dof] {
            return None;
        }
        let root = degree.iter().enumerate().find(|&(n, &d)| d == 1 && n != tip)?.0;
        if !fixed[z(root)] || !fixed[r(root)] {
            return None;
        }
        let x0 = nodes[root]?;
        let direction = if nodes[tip]? > x0 { 1.0 } else { -1.0 };
        let s = if (axis + 1) % 3 == rotation {
            -direction
        } else {
            direction
        };
        // Why: a lost low word in any station can outweigh the remaining load at a moving rest.
        let distance = |x: f64| {
            let mut dx = super::Expansion::default();
            dx.add(direction * x).ok()?;
            dx.add(-direction * x0).ok()?;
            Some(dx)
        };
        let length = &distance(nodes[tip]?)?;
        let mut stations = Vec::new();
        for (n, v) in nodes.iter().copied().enumerate() {
            let Some(x) = v else { continue };
            if n != tip && n != root && (degree[n] != 2 || fixed[z(n)] || fixed[r(n)]) {
                return None;
            }
            stations.push((direction * x, n));
        }
        stations.sort_by(|a, b| a.0.total_cmp(&b.0));
        if stations.first()?.1 != root || stations.last()?.1 != tip {
            return None;
        }
        let mut ordered = vec![0; degree.len()];
        for (i, &(_, n)) in stations.iter().enumerate() {
            ordered[n] = i;
        }
        if frames
            .iter()
            .any(|f| ordered[f.node_i.index].abs_diff(ordered[f.node_j.index]) != 1)
            || stations.windows(2).any(|pair| pair[0].0 == pair[1].0)
        {
            return None;
        }
        let fixed = fixed[if rotate { z(tip) } else { r(tip) }];
        let e = section.elastic_modulus;
        let i = section.second_moment_y;
        let motion = |d| prescribed.iter().find(|&&(j, _)| j == d).map_or(0.0, |&(_, x)| x);
        // Why: v=a*x²+b*x³ and its signed slope have zero virtual motion at the clamp.
        let (a, b, tip_action, tip_motion) = match (rotate, fixed) {
            (false, false) => (
                work_product(&[3.0], &[length])?,
                -1.0,
                work_product(&[6.0, e, i], &[])?,
                work_product(&[2.0], &[length, length, length])?,
            ),
            (false, true) => (
                work_product(&[3.0], &[length])?,
                -2.0,
                work_product(&[12.0, e, i], &[])?,
                work_product(&[], &[length, length, length])?,
            ),
            (true, false) => (
                work_product(&[s], &[])?,
                0.0,
                work_product(&[2.0, e, i], &[])?,
                work_product(&[2.0], &[length])?,
            ),
            (true, true) => (
                work_product(&[-s], &[length])?,
                s,
                work_product(&[4.0, e, i], &[length])?,
                work_product(&[], &[length, length])?,
            ),
        };
        // Why: the end shear and moment are −EI v‴ and s EI v″. Opposite face signs apply at the root.
        let mut applied_work = ExactAccumulator::new();
        for (_, n) in stations {
            let x = &distance(nodes[n]?)?;
            // Why: two applied forces with the same rounded total can lie on opposite sides of contact.
            let factors = |term: &crate::load_ledger::ForceTerm| match term.kind {
                crate::load_ledger::ForceTermKind::Term(x) => (x, 1.0),
                crate::load_ledger::ForceTermKind::Product(x, y) => (x, y),
            };
            for (f, factor) in load.terms_for(z(n)).map(factors) {
                add_work(&mut applied_work, &[f, factor], &[&a, x, x])?;
                add_work(&mut applied_work, &[b, f, factor], &[x, x, x])?;
            }
            for (m, factor) in load.terms_for(r(n)).map(factors) {
                add_work(&mut applied_work, &[2.0, s, m, factor], &[&a, x])?;
                add_work(&mut applied_work, &[3.0, s, b, m, factor], &[x, x])?;
            }
        }
        add_work(&mut applied_work, &[-6.0, e, i, b, motion(z(root))], &[])?;
        add_work(&mut applied_work, &[2.0, e, i, s, motion(r(root))], &[&a])?;
        if fixed && rotate {
            add_work(&mut applied_work, &[6.0, e, i, b, motion(z(tip))], &[])?;
        } else if fixed {
            add_work(&mut applied_work, &[-2.0, e, i, s, motion(r(tip))], &[&a])?;
            add_work(&mut applied_work, &[-6.0, e, i, s, b, motion(r(tip))], &[length])?;
        }
        // Why: subtract the prescribed work before rounding, even if the absolute tip motion rounds to the seat.
        let mut gap = applied_work.clone();
        for &term in &tip_action.terms {
            gap.add_product(-term, ground).ok()?;
        }
        if gap.is_zero() {
            return None;
        }
        // Why: the same imbalance divided by virtual motion gives the reaction, or by virtual action gives the gap.
        let reaction = -work_quotient(&gap, &tip_motion)?;
        Some(Self {
            dof,
            ground,
            reaction,
            opening: work_quotient(&gap, &tip_action)?,
            released: work_quotient(&applied_work, &tip_action)?,
            bearing: positive == (reaction > 0.0),
            defer_opening: repeated_motion && positive != (reaction > 0.0),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ContactFrame<'a> {
    pub repeated_contact: bool,
    pub only_if_stalled: bool,
    pub balances: &'a [TranslationBalance],
    pub elements: &'a [FrameElement],
    pub springs: &'a [(usize, f64)],
    pub ledger: Option<&'a AssembledForce>,
    pub terms: &'a [StiffnessContribution],
}

// Why: Near first contact even the sign of a provisional reaction can be lost to cancellation.
pub(super) fn gap_drives_trial(
    force: &[f64],
    displacement: &[f64],
    prescribed: &[(usize, f64)],
    residual: &[f64],
) -> Result<bool, StructuralError> {
    let mut work = ExactAccumulator::new();
    for (&load, &motion) in force.iter().zip(displacement) {
        work.add_product(load.abs(), motion.abs()).map_err(sum_range)?;
    }
    // Why: The residual is minus the reaction. The trial stop must supply more work than all applied loads.
    for &(i, motion) in prescribed {
        work.add_product(motion, residual[i]).map_err(sum_range)?;
    }
    Ok(work.signum() < 0)
}

// Why: A correction smaller than the spacing at the absolute motion can still dominate the relative movement.
pub(super) fn add(high: &mut f64, low: &mut f64, changes: &[f64]) -> Result<(), StructuralError> {
    let mut sum = ExactAccumulator::new();
    sum.add(*high).map_err(sum_range)?;
    sum.add(*low).map_err(sum_range)?;
    for &term in changes {
        sum.add(term).map_err(sum_range)?;
    }
    *high = checked_value(sum.round().map_err(sum_range)?)?;
    sum.add(-*high).map_err(sum_range)?;
    *low = checked_value(sum.round().map_err(sum_range)?)?;
    Ok(())
}

// Why: In a sensitive frame the original factor can give the correct direction but a poor step length.
pub(super) fn scale_increment(
    free: &[usize],
    rhs: &[f64],
    delta: &[f64],
    scale_exponents: &[i32],
    remainder: &mut [f64],
) -> Result<f64, StructuralError> {
    let mut work = ExactAccumulator::new();
    let mut energy = ExactAccumulator::new();
    // Why: Along d the minimum of elastic potential occurs at (d' rhs)/(d' K d), with K d = rhs − remainder.
    for (r, &i) in free.iter().enumerate() {
        let d = super::radix_scale(delta[r], scale_exponents[r])?;
        work.add_product(d, rhs[i]).map_err(sum_range)?;
        energy.add_product(d, rhs[i]).map_err(sum_range)?;
        energy.add_product(-d, remainder[i]).map_err(sum_range)?;
    }
    let work = work.round().map_err(sum_range)?;
    let energy = energy.round().map_err(sum_range)?;
    if work <= 0. || energy <= 0. {
        return Ok(1.);
    }
    let scale = super::checked_quotient(work, energy)?;
    for &i in free {
        let mut sum = ExactAccumulator::new();
        sum.add(rhs[i]).map_err(sum_range)?;
        sum.add_product(-scale, rhs[i]).map_err(sum_range)?;
        sum.add_product(scale, remainder[i]).map_err(sum_range)?;
        remainder[i] = sum.round().map_err(sum_range)?;
    }
    Ok(scale)
}

// Why: Expanding both products keeps rounding of the moment arm out of the deformation.
fn rigid_part(
    sum: &mut ExactAccumulator,
    root: FrameNode,
    tip: FrameNode,
    axis: usize,
    part: &[f64],
    sense: f64,
) -> Result<(), StructuralError> {
    let i = root.index * DOF_PER_NODE;
    sum.add(sense * part[i + axis]).map_err(sum_range)?;
    if axis < 3 {
        let a = (axis + 1) % 3;
        let b = (axis + 2) % 3;
        for (point, sign) in [(tip, sense), (root, -sense)] {
            sum.add_product(sign * part[i + 3 + a], point.coordinates[b]).map_err(sum_range)?;
            sum.add_product(-sign * part[i + 3 + b], point.coordinates[a]).map_err(sum_range)?;
        }
    }
    Ok(())
}

// Why: Subtract the translation and rotation of end i before rounding so only deformation remains at j.
fn relative(element: &FrameElement, u: &[f64], low: &[f64]) -> Result<[f64; ELEMENT_DOF], StructuralError> {
    let j = element.node_j.index * DOF_PER_NODE;
    let mut motion = [0.0; ELEMENT_DOF];
    for axis in 0..DOF_PER_NODE {
        let mut delta = ExactAccumulator::new();
        for part in [u, low] {
            delta.add(part[j + axis]).map_err(sum_range)?;
            rigid_part(&mut delta, element.node_i, element.node_j, axis, part, -1.0)?;
        }
        motion[DOF_PER_NODE + axis] = delta.round().map_err(sum_range)?;
    }
    Ok(motion)
}

// Why: The same lever arm couples rigid tip motion to joint rotation and tip force to joint moment.
fn joint_dofs(joint: FrameNode, tip: FrameNode, axis: usize) -> impl Iterator<Item = usize> {
    let i = joint.index * DOF_PER_NODE;
    let a = (axis + 1) % 3;
    let b = (axis + 2) % 3;
    [
        Some(i + axis),
        (axis < 3 && tip.coordinates[b] != joint.coordinates[b]).then_some(i + 3 + a),
        (axis < 3 && tip.coordinates[a] != joint.coordinates[a]).then_some(i + 3 + b),
    ].into_iter().flatten()
}

impl ContactFrame<'_> {
    fn incidence(elements: &[FrameElement], dimension: usize) -> Vec<usize> {
        let mut incident = vec![0; dimension / DOF_PER_NODE];
        for element in elements {
            incident[element.node_i.index] += 1;
            incident[element.node_j.index] += 1;
        }
        incident
    }

    // Why: A free tip adds no restraint in a bending plane in which it carries no load.
    pub(super) fn passive_ends(
        &self,
        force: &[f64],
        free: &[usize],
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<(), StructuralError> {
        let mut mobile = vec![false; u.len()];
        let mut driven = vec![false; u.len()];
        for &d in free {
            mobile[d] = true;
            driven[d] = force[d] != 0.0;
            if let Some(ledger) = self.ledger {
                let mut load = ExactAccumulator::new();
                ledger.accumulate_dof(d, &mut load, false).map_err(sum_range)?;
                driven[d] |= !load.is_zero();
            }
        }
        let incident = Self::incidence(self.elements, u.len());
        let mut grounded = vec![false; u.len()];
        for &(d, _) in self.springs {
            grounded[d] = true;
        }
        let mut edges = Vec::new();
        let mut passive = Vec::new();
        let blocks = self.terms.chunks_exact(ELEMENT_DOF * ELEMENT_DOF);
        for (e, terms) in self.elements.iter().zip(blocks) {
            let mut omitted = [false; ELEMENT_DOF];
            if let Some((tip, root)) = [(e.node_i, e.node_j), (e.node_j, e.node_i)]
                .into_iter().find(|(tip, root)| incident[tip.index] == 1 && incident[root.index] > 1)
            {
                let map = element_dof_map(e.node_i.index, e.node_j.index);
                let pairs: Vec<_> = terms.iter().enumerate()
                    .filter(|(_, t)| t.value != 0.0)
                    .map(|(i, _)| [i / ELEMENT_DOF, i % ELEMENT_DOF])
                    .collect();
                // Why: A tip can carry thrust while remaining free in bending and torsion.
                for block in crate::rigid_body::objective_sub_bodies(ELEMENT_DOF, &pairs)? {
                    let at_tip = |i: usize| map[i] / DOF_PER_NODE == tip.index;
                    let ends = block.iter().copied().filter(|&i| at_tip(i));
                    if ends.clone().next().is_none() || ends.clone().any(|i| {
                        let d = map[i];
                        !mobile[d] || driven[d] || grounded[d]
                    }) {
                        continue;
                    }
                    for i in ends {
                        passive.push((tip, root, map[i] % DOF_PER_NODE));
                    }
                    for i in block {
                        omitted[i] = true;
                    }
                }
            }
            for (i, term) in terms.iter().enumerate() {
                if omitted[i / ELEMENT_DOF] || term.value == 0.0 || !mobile[term.row] {
                    continue;
                }
                if mobile[term.col] {
                    edges.push([term.row, term.col]);
                } else if u[term.col] != 0.0 {
                    driven[term.row] = true;
                }
            }
        }
        if passive.is_empty() {
            return Ok(());
        }
        // Why: After static condensation, positive definiteness makes the unloaded block's null motion unique.
        for block in crate::rigid_body::objective_sub_bodies(u.len(), &edges)? {
            if block.iter().all(|&d| !driven[d]) {
                for i in block {
                    if mobile[i] {
                        u[i] = 0.0;
                        low[i] = 0.0;
                    }
                }
            }
        }
        for (tip, root, axis) in passive {
            let j = tip.index * DOF_PER_NODE + axis;
            let mut sum = ExactAccumulator::new();
            for part in [&*u, &*low] {
                rigid_part(&mut sum, root, tip, axis, part, 1.0)?;
            }
            u[j] = checked_value(sum.round().map_err(sum_range)?)?;
            sum.add(-u[j]).map_err(sum_range)?;
            low[j] = checked_value(sum.round().map_err(sum_range)?)?;
        }
        Ok(())
    }

    // Why: An unloaded axial run carries constant force. Subtracting separate nearly equal updates can lose that relation.
    pub(super) fn interpolate_axial<R: super::Represented + ?Sized>(
        &self,
        equations: &R,
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<Vec<TranslationBalance>, StructuralError> {
        let system = equations.view();
        let mut held = Vec::new();
        let mut links = vec![None; u.len()];
        for &i in system.free_dofs {
            let axis = i % DOF_PER_NODE;
            if axis >= 3 || system.force[i] != 0.0 {
                continue;
            }
            let mut row = equations.row(i).filter(|&(_, k)| k != 0.0);
            let mut adjacent = row.clone().filter(|&(j, _)| j != i);
            let (Some((a, ka)), Some((b, kb)), None) = (adjacent.next(), adjacent.next(), adjacent.next()) else {
                continue;
            };
            if a % DOF_PER_NODE != axis || b % DOF_PER_NODE != axis || ka >= 0.0 || kb >= 0.0
                || !row.any(|(j, k)| j == i && k == -ka - kb)
            {
                continue;
            }
            if let Some(ledger) = self.ledger {
                let mut force = ExactAccumulator::new();
                ledger.accumulate_dof(i, &mut force, false).map_err(sum_range)?;
                if !force.is_zero() {
                    continue;
                }
            }
            links[i] = Some([(a, -ka), (b, -kb)]);
        }
        // Why: Even a spring absorbed into the rounded diagonal can carry load.
        for &(i, _) in self.springs {
            links[i] = None;
        }
        let mut fixed = vec![false; u.len()];
        for &(i, value) in system.prescribed {
            fixed[i] = value == 0.0;
        }
        // Why: Trace an axial run from its fixed base even when the held end comes first in the model.
        let clamped = |i: usize| {
            let start = i - i % DOF_PER_NODE;
            fixed[start..start + DOF_PER_NODE].iter().all(|&v| v)
        };
        let mut bases: Vec<_> = system.prescribed.iter().filter_map(|&(i, _)| fixed[i].then_some(i)).collect();
        bases.sort_by_key(|&i| !clamped(i));
        for base in bases {
            for (first, _) in equations.row(base).filter(|&(j, k)| j != base && k != 0.0) {
                let Some(pair) = links[first] else { continue };
                let Some((_, k)) = pair.iter().find(|&&(j, _)| j == base) else { continue };
                let mut scale = *k;
                let mut path = vec![(first, *k)];
                let (mut previous, mut end) = (base, first);
                while let Some(pair) = links[end].take() {
                    let (next, stiffness) = if pair[0].0 == previous { pair[1] } else { pair[0] };
                    scale = scale.min(stiffness);
                    path.push((next, stiffness));
                    (previous, end) = (end, next);
                }
                // Why: Only ratios of compliances matter. A dimensional reciprocal can exceed the working range.
                let mut sum = ExactAccumulator::new();
                for (_, stiffness) in &mut path {
                    sum.add(super::checked_quotient(scale, *stiffness)?).map_err(sum_range)?;
                    *stiffness = sum.round().map_err(sum_range)?;
                }
                let (_, total) = path.pop().expect("the run includes its end");
                // Why: At an unloaded subdivision the base thrust also acts at the far end of the series.
                if self.ledger.is_none() && clamped(base) {
                    if let Some(load) = self.run_resultant(system.force, system.prescribed, base, first, *k, end) {
                        let balance = TranslationBalance {
                            axial_run: None,
                            dof: end,
                            stiffness: super::checked_quotient(scale, total)?,
                            load,
                        };
                        if system.free_dofs.contains(&end) {
                            balance.shift(system.free_dofs, u, low)?;
                        } else {
                            held.push(balance);
                        }
                    }
                }
                for (i, part) in path {
                    let fraction = super::checked_quotient(part, total)?;
                    let mut value = ExactAccumulator::new();
                    value.add_product(u[end], fraction).map_err(sum_range)?;
                    value.add_product(low[end], fraction).map_err(sum_range)?;
                    u[i] = value.round().map_err(sum_range)?;
                    value.add(-u[i]).map_err(sum_range)?;
                    low[i] = value.round().map_err(sum_range)?;
                }
            }
        }
        Ok(held)
    }

    // Why: A free arm transmits its force and moment to the joint independently of its stiffness.
    pub(super) fn restore_unloaded_motion(
        &self,
        system: super::Equations<'_>,
        residual: &[super::ResidualRow],
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<bool, StructuralError> {
        let incident = Self::incidence(self.elements, u.len());
        let mut mobile = vec![false; u.len()];
        let mut driven = vec![false; u.len()];
        for &d in system.free_dofs {
            mobile[d] = true;
            driven[d] = system.force[d] != 0.;
        }
        let mut sprung = vec![false; incident.len()];
        for &(d, _) in self.springs {
            sprung[d / DOF_PER_NODE] = true;
        }
        let mut arms = Vec::new();
        let mut edges = Vec::new();
        let blocks = self.terms.chunks_exact(ELEMENT_DOF * ELEMENT_DOF);
        for (e, terms) in self.elements.iter().zip(blocks) {
            let ends = [(e.node_i, e.node_j), (e.node_j, e.node_i)];
            if let Some((tip, joint)) = ends.into_iter().find(|(t, j)| {
                incident[t.index] == 1 && incident[j.index] > 1 && !sprung[t.index]
            }) {
                let j = tip.index * DOF_PER_NODE;
                let free = &mobile[j..j + DOF_PER_NODE];
                let loaded = driven[j..j + DOF_PER_NODE].iter().any(|&v| v);
                if free.iter().all(|&v| v) || (!loaded && free.iter().any(|&v| v)) {
                    // Why: Mark each term separately. Cancellation must never conceal a real driving force.
                    for axis in 0..DOF_PER_NODE {
                        if driven[j + axis] {
                            for d in joint_dofs(joint, tip, axis) {
                                driven[d] = mobile[d];
                            }
                        }
                    }
                    arms.push((joint, tip, loaded));
                    continue;
                }
            }
            for t in terms {
                if t.value != 0. && mobile[t.row] && mobile[t.col] && t.row != t.col {
                    edges.push([t.row, t.col]);
                }
            }
        }
        if arms.is_empty() {
            return Ok(false);
        }
        for block in crate::rigid_body::objective_sub_bodies(u.len(), &edges)? {
            if block.iter().any(|&d| driven[d]) {
                for d in block {
                    driven[d] = true;
                }
            }
        }
        // Why: A partially held tip is passive only if no driven joint motion can move any of its held directions.
        for &(joint, tip, _) in &arms {
            for axis in 0..DOF_PER_NODE {
                if !mobile[tip.index * DOF_PER_NODE + axis]
                    && joint_dofs(joint, tip, axis).any(|d| driven[d])
                {
                    return Ok(false);
                }
            }
        }
        if !residual.iter().any(|r| !r.passed && !driven[r.global_dof]) {
            return Ok(false);
        }
        // Why: A loaded tip follows the joint correction without changing its own deformation.
        let mut removed = vec![0.0; u.len()];
        let mut removed_low = vec![0.0; u.len()];
        for &(joint, tip, _) in &arms {
            for axis in 0..DOF_PER_NODE {
                let i = joint.index * DOF_PER_NODE + axis;
                if !driven[i] {
                    removed[i] = u[i];
                    removed_low[i] = low[i];
                }
                driven[tip.index * DOF_PER_NODE + axis] = true;
            }
        }
        for &d in system.free_dofs {
            if !driven[d] {
                u[d] = 0.;
                low[d] = 0.;
            }
        }
        for (joint, tip, loaded) in arms {
            for axis in 0..DOF_PER_NODE {
                let j = tip.index * DOF_PER_NODE + axis;
                if !mobile[j] {
                    continue;
                }
                let mut sum = ExactAccumulator::new();
                if loaded {
                    sum.add(u[j]).map_err(sum_range)?;
                    sum.add(low[j]).map_err(sum_range)?;
                    for part in [&removed, &removed_low] {
                        rigid_part(&mut sum, joint, tip, axis, part, -1.)?;
                    }
                } else {
                    for part in [&*u, &*low] {
                        rigid_part(&mut sum, joint, tip, axis, part, 1.)?;
                    }
                }
                u[j] = checked_value(sum.round().map_err(sum_range)?)?;
                sum.add(-u[j]).map_err(sum_range)?;
                low[j] = checked_value(sum.round().map_err(sum_range)?)?;
            }
        }
        Ok(true)
    }

    // Why: A terminal displacement is the joint's rigid motion plus deformation of the arm.
    pub(super) fn restore_relative_blocks(
        &self,
        system: super::Equations<'_>,
        residual: &[super::ResidualRow],
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<bool, StructuralError> {
        let mut mobile = vec![false; u.len()];
        let mut drive = vec![Some(0.0); u.len()];
        for &d in system.free_dofs {
            mobile[d] = true;
            drive[d] = Some(system.force[d]);
            if let Some(ledger) = self.ledger {
                let mut remainder = ExactAccumulator::new();
                ledger.accumulate_dof(d, &mut remainder, false).map_err(sum_range)?;
                remainder.add(-system.force[d]).map_err(sum_range)?;
                if !remainder.is_zero() { drive[d] = None; }
            }
        }
        let mut absolute: Vec<_> = mobile.iter().map(|v| !v).collect();
        for &(d, _) in self.springs {
            absolute[d] = true;
        }
        let mut degree = Self::incidence(self.elements, u.len());
        let mut adjacent = vec![Vec::new(); degree.len()];
        for (n, e) in self.elements.iter().enumerate() {
            for node in [e.node_i.index, e.node_j.index] {
                adjacent[node].push(n);
            }
        }
        let mut leaves: Vec<_> = degree.iter().enumerate().filter_map(|(i, &d)| (d == 1).then_some(i)).collect();
        let mut removed = vec![false; self.elements.len()];
        let mut edges = Vec::new();
        let mut arms = Vec::new();
        let width = ELEMENT_DOF * ELEMENT_DOF;
        while let Some(node) = leaves.pop() {
            let j = node * DOF_PER_NODE;
            if absolute[j..j + DOF_PER_NODE].iter().all(|&m| m) {
                continue;
            }
            let Some(&n) = adjacent[node].iter().find(|&&e| !removed[e]) else { continue };
            let member = &self.elements[n];
            let (tip, joint) = if member.node_i.index == node {
                (member.node_i, member.node_j)
            } else {
                (member.node_j, member.node_i)
            };
            if degree[joint.index] <= 1 { continue; }
            removed[n] = true;
            degree[joint.index] = degree[joint.index].saturating_sub(1);
            if degree[joint.index] == 1 {
                leaves.push(joint.index);
            }
            let terms = &self.terms[n * width..(n + 1) * width];
            // Why: Retain the absolute coordinates used by a restraint or spring downstream.
            let mut basis = [[None; 4]; DOF_PER_NODE];
            for axis in 0..DOF_PER_NODE {
                let d = j + axis;
                if mobile[d] {
                    basis[axis][0] = Some(d);
                }
                for (k, i) in joint_dofs(joint, tip, axis).filter(|&i| mobile[i]).enumerate() {
                    if absolute[d] {
                        absolute[i] = true;
                        basis[axis][k + 1] = Some(i);
                    } else if drive[d] != Some(0.) {
                        // Why: Transfer a single load through its own coordinate. Only exact opposites cancel.
                        drive[i] = match (i % DOF_PER_NODE == axis, drive[i], drive[d]) {
                            (true, Some(0.), load) => load,
                            (true, Some(a), Some(b)) if a == -b => Some(0.),
                            _ => None,
                        };
                    }
                }
            }
            // Why: In relative coordinates only the tip block acts on the arm's deformation.
            for t in terms {
                if t.value == 0. || t.row / DOF_PER_NODE != tip.index || t.col / DOF_PER_NODE != tip.index {
                    continue;
                }
                for &a in basis[t.row % DOF_PER_NODE].iter().flatten() {
                    for &b in basis[t.col % DOF_PER_NODE].iter().flatten() {
                        if a != b {
                            edges.push([a, b]);
                        }
                    }
                }
            }
            arms.push((joint, tip));
        }
        for (skip, terms) in removed.iter().zip(self.terms.chunks_exact(width)) {
            if !skip {
                for t in terms {
                    if t.value != 0. && mobile[t.row] && mobile[t.col] && t.row != t.col {
                        edges.push([t.row, t.col]);
                    }
                }
            }
        }
        if arms.is_empty() {
            return Ok(false);
        }
        let mut driven: Vec<_> = drive.iter().map(|v| *v != Some(0.)).collect();
        for block in crate::rigid_body::objective_sub_bodies(u.len(), &edges)? {
            if block.iter().any(|&d| driven[d]) {
                for d in block {
                    driven[d] = true;
                }
            }
        }
        if !residual.iter().any(|r| (!r.passed || self.repeated_contact) && !driven[r.global_dof]) {
            return Ok(false);
        }
        // Why: Positive definiteness makes zero the unique solution in each undriven component.
        let prior = u.to_vec();
        let tail = low.to_vec();
        for &d in system.free_dofs {
            if !driven[d] {
                u[d] = 0.;
                low[d] = 0.;
            }
        }
        for (joint, tip) in arms.into_iter().rev() {
            for axis in 0..DOF_PER_NODE {
                let j = tip.index * DOF_PER_NODE + axis;
                if absolute[j] { continue; }
                let mut sum = ExactAccumulator::new();
                if driven[j] {
                    for part in [&prior, &tail] {
                        sum.add(part[j]).map_err(sum_range)?;
                        rigid_part(&mut sum, joint, tip, axis, part, -1.)?;
                    }
                }
                for part in [&*u, &*low] {
                    rigid_part(&mut sum, joint, tip, axis, part, 1.)?;
                }
                u[j] = checked_value(sum.round().map_err(sum_range)?)?;
                sum.add(-u[j]).map_err(sum_range)?;
                low[j] = checked_value(sum.round().map_err(sum_range)?)?;
            }
        }
        Ok(true)
    }

    // Why: A partial restraint can couple a terminal member to the next member in series.
    pub(super) fn restrained_joints(&self, free: &[usize], size: usize) -> Option<Vec<bool>> {
        let degree = Self::incidence(self.elements, size);
        let mobile = self.free_of_ground(free, size);
        let mut joints = vec![false; degree.len()];
        for e in self.elements {
            for (tip, joint) in [(e.node_i.index, e.node_j.index), (e.node_j.index, e.node_i.index)] {
                let start = tip * DOF_PER_NODE;
                let end = &mobile[start..start + DOF_PER_NODE];
                if degree[tip] == 1 && degree[joint] == 2
                    && end.iter().any(|&v| v) && end.iter().any(|&v| !v)
                {
                    joints[joint] = true;
                }
            }
        }
        joints.iter().any(|&v| v).then_some(joints)
    }

    // Why: Even the shortest free-row dot product can lose the soft direction of the increment.
    pub(super) fn scale_corrections<R: super::Represented + ?Sized>(
        &self, equations: &R, free: &[usize], size: usize, rcond: f64,
    ) -> bool {
        if !self.balances.is_empty() || !self.coupled_overhang(free, size) {
            return false;
        }
        let mut moving = vec![false; size];
        for &i in free {
            moving[i] = true;
        }
        // Why: K times the correction uses only free columns, with one multiply and add per nonzero.
        free.iter().all(|&i| {
            let terms = equations.row(i).filter(|&(j, k)| moving[j] && k != 0.).count();
            rcond <= super::gamma(2 * terms)
        })
    }

    // Why: Hold the boundary motion fixed and enforce the failed station equations as one system.
    pub(super) fn restore_stations<R: super::Represented + ?Sized, P: super::PreparedGate + ?Sized>(
        &self,
        equations: &R,
        prepared: &P,
        residual: &[super::ResidualRow],
        restrained: Option<(&[bool], &[usize])>,
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<bool, StructuralError> {
        let system = equations.view();
        // Why: An adjacent translation or rotation at the same station can balance the failed equation.
        let mut failing = vec![false; u.len()];
        let mut local = vec![false; u.len()];
        if let Some((_, prior_failures)) = restrained {
            for &i in prior_failures {
                failing[i] = true;
            }
        }
        for row in residual {
            let i = row.global_dof;
            failing[i] |= !row.passed;
            local[i] = failing[i] || equations.row(i).filter(|&(j,k)| j != i && k != 0.).all(|(j,k)| {
                j % DOF_PER_NODE == i % DOF_PER_NODE && k < 0.
            });
        }
        let mut connected = Vec::new();
        for &i in system.free_dofs {
            for (j, k) in equations.row(i) {
                if k != 0. && i != j && local[i] && local[j] {
                    connected.push([i,j]);
                }
            }
        }
        for block in crate::rigid_body::objective_sub_bodies(u.len(), &connected)? {
            if block.iter().any(|&i| failing[i]) {
                for i in block { failing[i] = true; }
            }
        }
        let mut inside = vec![false; u.len()];
        for &i in system.free_dofs {
            inside[i] = failing[i] || equations.row(i).any(|(j,k)| {
                k != 0. && i / DOF_PER_NODE == j / DOF_PER_NODE && failing[j]
            });
        }
        if let Some((joints, _)) = restrained {
            // Why: Carry the axial or torsional correction to the return joint without shifting upstream stations.
            let station = inside.clone();
            let paired = |i: usize, j: usize| equations.row(i)
                .all(|(c, k)| k == 0. || c == j || c / DOF_PER_NODE != j / DOF_PER_NODE);
            for &i in system.free_dofs {
                inside[i] |= joints[i / DOF_PER_NODE] && equations.row(i).any(|(j, k)| {
                    station[j] && k < 0. && i % DOF_PER_NODE == j % DOF_PER_NODE && paired(i, j) && paired(j, i)
                });
            }
        }
        if self.only_if_stalled || restrained.is_some() {
            // Why: A guided branch can leave a free rotation coupled only to the equations being corrected.
            let mut outside = vec![false; u.len()];
            for &i in system.free_dofs {
                outside[i] = !inside[i];
            }
            let degree = Self::incidence(self.elements, u.len());
            let station = inside.clone();
            for &i in system.free_dofs {
                if outside[i] && (self.only_if_stalled || degree[i / DOF_PER_NODE] != 1 || i % DOF_PER_NODE >= 3)
                    && equations.row(i).any(|(j, k)| k != 0. && station[j])
                    && equations.row(i).all(|(j, k)| i == j || k == 0. || !outside[j]
                        || (restrained.is_some() && u[j] == 0. && low[j] == 0.))
                {
                    inside[i] = true;
                }
            }
            if let Some((joints, _)) = restrained {
                // Why: Follow the corrected joint to its return end, keeping translations of separate branches fixed.
                let station = inside.clone();
                for &i in system.free_dofs {
                    if degree[i / DOF_PER_NODE] == 1 && equations.row(i).any(|(j, k)| {
                        k != 0. && station[j] && joints[j / DOF_PER_NODE]
                    }) {
                        inside[i] = true;
                    }
                }
            }
        }
        let selected: Vec<_> = system.free_dofs.iter().enumerate()
            .filter_map(|(r, &i)| inside[i].then_some(r)).collect();
        if selected.is_empty() || selected.len() == system.free_dofs.len() {
            return Ok(false);
        }
        let mut index = vec![None; u.len()];
        let mut dofs = Vec::new();
        let mut first: Vec<_> = (0..selected.len()).collect();
        let mut rhs = Vec::new();
        let scales = prepared.gate_scale_exponents();
        for (n, &r) in selected.iter().enumerate() {
            let d = system.free_dofs[r];
            index[d] = Some(n);
            dofs.push(d);
        }
        for (n, &d) in dofs.iter().enumerate() {
            let mut balance = ExactAccumulator::new();
            if let Some(ledger) = self.ledger {
                ledger.accumulate_dof(d, &mut balance, false).map_err(sum_range)?;
            } else {
                balance.add(system.force[d]).map_err(sum_range)?;
            }
            for (j, k) in equations.row(d).filter(|&(_, k)| k != 0.) {
                if let Some(i) = index[j] {
                    if n.abs_diff(i) >= ELEMENT_DOF {
                        return Ok(false);
                    }
                    first[n.max(i)] = first[n.max(i)].min(n.min(i));
                }
                balance.add_product(-k, u[j]).map_err(sum_range)?;
                balance.add_product(-k, low[j]).map_err(sum_range)?;
            }
            rhs.push(balance.round_scaled(scales[selected[n]]).map_err(sum_range)?);
        }
        let rows = selected.iter().enumerate().map(|(n, &r)| {
            (first[n]..=n).map(|j| prepared.gate_value(r, selected[j])).collect()
        }).collect();
        let profile = super::ProfileFactor { first, rows, order: (0..dofs.len()).collect() };
        let (factor, _) = profile.factor_structural_profile(&dofs)?;
        for ((&d, &r), change) in dofs.iter().zip(&selected).zip(factor.solve(&rhs)?) {
            add(&mut u[d], &mut low[d], &[super::radix_scale(change, scales[r])?])?;
        }
        Ok(true)
    }

    fn run_resultant(
        &self,
        force: &[f64],
        prescribed: &[(usize, f64)],
        base: usize,
        first: usize,
        stiffness: f64,
        end: usize,
    ) -> Option<f64> {
        let axis = base % DOF_PER_NODE;
        if prescribed.iter().any(|&(i, _)| i % DOF_PER_NODE == axis && i != base && i != end)
            || self.springs.iter().any(|&(i, _)| i % DOF_PER_NODE == axis)
        {
            return None;
        }
        let mut fixed = vec![false; force.len()];
        let start = base - axis;
        fixed[start..start + DOF_PER_NODE].fill(true);
        let cut = TranslationBalance::sum_axis(axis, &fixed, self.terms, force, None, false)?;
        (cut.dof == first && cut.stiffness == stiffness).then_some(cut.load)
    }

    // Why: A tip takes the motion of its joint through translation and rotation, even on an axis-aligned arm.
    pub(super) fn coupled_overhang(&self, free: &[usize], dimension: usize) -> bool {
        let incident = Self::incidence(self.elements, dimension);
        let mut moving = vec![false; dimension];
        for &d in free {
            moving[d] = true;
        }
        self.terms.iter().any(|term| {
            let tip = term.row / DOF_PER_NODE;
            let joint = term.col / DOF_PER_NODE;
            let axis = term.row % DOF_PER_NODE;
            term.value != 0.0
                && incident[tip] == 1
                && incident[joint] > 1
                && moving[term.row]
                && moving[term.col]
                && axis < 3
                && axis != term.col % DOF_PER_NODE
        })
    }

    // Why: A return run can couple two moving joints just as a free arm couples its tip to the joint.
    pub(super) fn coupled_loop(&self, free: &[usize], dimension: usize) -> bool {
        let mut moving = vec![false; dimension];
        for &d in free {
            moving[d] = true;
        }
        // Why: Fully clamped ends share a common zero motion even if they are at different locations.
        let ground = dimension / DOF_PER_NODE;
        let endpoint = |node: usize| {
            let i = node * DOF_PER_NODE;
            if moving[i..i + DOF_PER_NODE].iter().any(|&m| m) { node } else { ground }
        };
        let mut links = Vec::new();
        let mut uncoupled = Vec::new();
        let blocks = self.terms.chunks_exact(ELEMENT_DOF * ELEMENT_DOF);
        for (element, block) in self.elements.iter().zip(blocks) {
            let edge = [endpoint(element.node_i.index), endpoint(element.node_j.index)];
            links.push(edge);
            if !block.iter().any(|t| {
                let axis = t.row % DOF_PER_NODE;
                t.value != 0. && moving[t.row] && moving[t.col] && axis < 3 && axis != t.col % DOF_PER_NODE
                    && t.row / DOF_PER_NODE != t.col / DOF_PER_NODE
            }) {
                uncoupled.push(edge);
            }
        }
        // Why: Cutting a bridge adds one component. A smaller increase puts a coupled member on a cycle.
        let cuts = links.len() - uncoupled.len();
        let components = |edges: &[[usize; 2]]| crate::rigid_body::objective_sub_bodies(ground + 1, edges);
        cuts > 0 && matches!((components(&links), components(&uncoupled)),
            (Ok(all), Ok(rest)) if rest.len() < all.len() + cuts)
    }

    pub(super) fn motions(
        &self,
        free: &[usize],
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<Vec<[f64; ELEMENT_DOF]>, StructuralError> {
        // Why: A common shift preserves relative movement. A held seat already has its prescribed value.
        for balance in self.balances {
            let d = balance.dof;
            if free.contains(&d) {
                balance.shift(free, u, low)?;
            }
            // Why: Recover each eliminated station from its neighbour towards the seat.
            if let Some(run) = &balance.axial_run {
                for station in run.stations.iter().rev() {
                    station.restore(u, low)?;
                }
            }
        }
        self.member_motions(u, low)
    }

    // Why: The rounded joint rows can lose the moment of a small tip force beside a much larger transverse load.
    pub(super) fn arm_moment_residual(
        &self,
        free: &[usize],
        loads: &[f64],
        motions: &[[f64; ELEMENT_DOF]],
        residual: &mut [f64],
    ) -> Result<(), StructuralError> {
        if self.ledger.is_some() {
            return Ok(());
        }
        let degree = Self::incidence(self.elements, loads.len());
        if degree.iter().all(|&n| n < 3) {
            return Ok(());
        }
        let mobile = self.free_of_ground(free, loads.len());
        let blocks = self.terms.chunks_exact(ELEMENT_DOF * ELEMENT_DOF);
        for ((e, motion), block) in self.elements.iter().zip(motions).zip(blocks) {
            for (joint, tip, row) in [(e.node_i, e.node_j, 0), (e.node_j, e.node_i, DOF_PER_NODE)] {
                let n = tip.index * DOF_PER_NODE;
                if degree[tip.index] != 1 || degree[joint.index] < 3
                    || !mobile[n..n + DOF_PER_NODE].iter().all(|&v| v)
                {
                    continue;
                }
                // Why: Replace this arm's joint moment by the opposite tip action and its lever arm.
                for axis in 0..3 {
                    let m = joint.index * DOF_PER_NODE + 3 + axis;
                    if !mobile[m] {
                        continue;
                    }
                    let mut sum = ExactAccumulator::new();
                    sum.add(residual[m]).map_err(sum_range)?;
                    let start = (row + 3 + axis) * ELEMENT_DOF;
                    for (term, &value) in block[start..start + ELEMENT_DOF].iter().zip(motion) {
                        sum.add_product(term.value, value).map_err(sum_range)?;
                    }
                    let a = (axis + 1) % 3;
                    let b = (axis + 2) % 3;
                    // Why: With residual defined as load minus action, the free tip action is load minus residual.
                    for (part, sign) in [(loads, 1.), (&*residual, -1.)] {
                        sum.add(sign * part[n + 3 + axis]).map_err(sum_range)?;
                        for (node, sense) in [(tip, sign), (joint, -sign)] {
                            sum.add_product(sense * node.coordinates[a], part[n + b]).map_err(sum_range)?;
                            sum.add_product(-sense * node.coordinates[b], part[n + a]).map_err(sum_range)?;
                        }
                    }
                    residual[m] = sum.round().map_err(sum_range)?;
                }
            }
        }
        Ok(())
    }

    fn free_of_ground(&self, free: &[usize], size: usize) -> Vec<bool> {
        let mut mobile = vec![false; size];
        for &d in free {
            mobile[d] = true;
        }
        for &(d, _) in self.springs {
            mobile[d] = false;
        }
        mobile
    }

    // Why: At a fork the reaction balances the free branches together, including their applied tip loads.
    pub(super) fn balance_attached_tips(
        &self, free: &[usize], reactions: &mut [f64],
    ) -> Result<(), StructuralError> {
        let degree = Self::incidence(self.elements, reactions.len());
        if degree.iter().all(|&n| n < 3) {
            return Ok(());
        }
        let mobile = self.free_of_ground(free, reactions.len());
        let mut held = vec![true; reactions.len()];
        for &d in free {
            held[d] = false;
        }
        let mut tips = vec![Vec::new(); reactions.len()];
        for e in self.elements {
            for (joint, tip) in [(e.node_i.index, e.node_j.index), (e.node_j.index, e.node_i.index)] {
                if degree[tip] != 1 || degree[joint] < 3 {
                    continue;
                }
                for axis in 0..3 {
                    let j = joint * DOF_PER_NODE + axis;
                    let i = tip * DOF_PER_NODE + axis;
                    if held[j] && mobile[i] {
                        tips[j].push(reactions[i]);
                    }
                }
            }
        }
        for (reaction, mut terms) in reactions.iter_mut().zip(tips) {
            if !terms.is_empty() {
                terms.push(*reaction);
                *reaction = crate::exact_sum::exact_rounded_sum(terms).map_err(sum_range)?;
            }
        }
        Ok(())
    }

    pub(super) fn member_motions(
        &self,
        u: &[f64],
        low: &[f64],
    ) -> Result<Vec<[f64; ELEMENT_DOF]>, StructuralError> {
        self.elements.iter().map(|element| relative(element, u, low)).collect()
    }

    // Why: The increment is driven by the residual, with zero prescribed motion and no absolute translation target.
    pub(super) fn increment_residual(
        &self,
        rhs: &[f64],
        free: &[usize],
        delta: &[f64],
        scale_exponents: &[i32],
    ) -> Result<Vec<f64>, StructuralError> {
        let mut increment = vec![0.0; rhs.len()];
        for (r, &i) in free.iter().enumerate() {
            increment[i] = super::radix_scale(delta[r], scale_exponents[r])?;
        }
        let mut zero = vec![0.0; rhs.len()];
        let homogeneous = Self {
            ledger: None,
            balances: &[],
            ..*self
        };
        let motions = homogeneous.motions(free, &mut increment, &mut zero)?;
        homogeneous.residual(rhs, &increment, &zero, &motions)
    }

    // Why: The negative of the residual gives the reaction with the same displacement and load basis.
    pub(super) fn residual(
        &self,
        force: &[f64],
        u: &[f64],
        low: &[f64],
        motions: &[[f64; ELEMENT_DOF]],
    ) -> Result<Vec<f64>, StructuralError> {
        let mut rhs = vec![ExactAccumulator::new(); force.len()];
        for (i, sum) in rhs.iter_mut().enumerate() {
            match self.ledger {
                Some(ledger) => ledger.accumulate_dof(i, sum, false),
                None => sum.add(force[i]),
            }
            .map_err(sum_range)?;
        }
        // Why: The assembly stores each complete frame matrix followed by one diagonal term per spring.
        let mut terms = self.terms.iter();
        for (element, motion) in self.elements.iter().zip(motions) {
            let map = element_dof_map(element.node_i.index, element.node_j.index);
            for row in map {
                for (col, &value) in map.iter().zip(motion) {
                    let term = terms
                        .next()
                        .filter(|t| t.row == row && t.col == *col)
                        .ok_or(StructuralError::InvalidInput("frame contribution order"))?;
                    rhs[row].add_product(-term.value, value).map_err(sum_range)?;
                }
            }
        }
        for &(dof, k) in self.springs {
            let term = terms
                .next()
                .filter(|t| t.row == dof && t.col == dof && t.value == k)
                .ok_or(StructuralError::InvalidInput("spring contribution order"))?;
            rhs[dof].add_product(-term.value, u[dof]).map_err(sum_range)?;
            rhs[dof].add_product(-term.value, low[dof]).map_err(sum_range)?;
        }
        if terms.next().is_some() {
            return Err(StructuralError::InvalidInput("unaccounted frame contribution"));
        }
        rhs.iter().map(|r| r.round().map_err(sum_range)).collect()
    }
}

#[derive(Debug, Clone)]
pub(super) struct AxialRun {
    stations: Vec<AxialStation>,
    loaded: bool,
}

#[derive(Debug, Clone)]
struct AxialStation {
    dof: usize,
    next: usize,
    fraction: f64,
    offset: f64,
    free_tips: Vec<usize>,
}

impl AxialStation {
    fn restore(&self, u: &mut [f64], low: &mut [f64]) -> Result<(), StructuralError> {
        let previous = (u[self.dof], low[self.dof]);
        let mut movement = ExactAccumulator::new();
        movement.add(self.offset).map_err(sum_range)?;
        movement.add_product(self.fraction, u[self.next]).map_err(sum_range)?;
        movement.add_product(self.fraction, low[self.next]).map_err(sum_range)?;
        u[self.dof] = movement.round().map_err(sum_range)?;
        movement.add(-u[self.dof]).map_err(sum_range)?;
        low[self.dof] = movement.round().map_err(sum_range)?;
        // Why: The side arm follows the station without a change in its own deformation.
        let shift = [u[self.dof], low[self.dof], -previous.0, -previous.1];
        for &tip in &self.free_tips {
            add(&mut u[tip], &mut low[tip], &shift)?;
        }
        Ok(())
    }
}

// Why: A side arm with a free axial translation transmits its force to the station at which it joins.
#[derive(Default)]
struct FeedJoint<'a> {
    neighbours: Vec<(usize, f64, &'a FrameElement)>,
    free_tips: Vec<usize>,
}

impl<'a> FeedJoint<'a> {
    fn collect(
        rest: usize, fixed: &[bool], ground: &[f64], elements: &'a [FrameElement], terms: &[StiffnessContribution],
    ) -> Option<Vec<Self>> {
        let axis = rest % DOF_PER_NODE;
        let incidence = ContactFrame::incidence(elements, fixed.len());
        let mut joints: Vec<_> = (0..incidence.len()).map(|_| Self::default()).collect();
        let blocks = terms.chunks_exact(ELEMENT_DOF * ELEMENT_DOF);
        if !blocks.remainder().is_empty() || blocks.len() != elements.len() {
            return None;
        }
        for (member, block) in elements.iter().zip(blocks) {
            let (a, b) = (member.node_i.index, member.node_j.index);
            let side = [(a, b), (b, a)].into_iter().find(|&(tip, joint)| {
                let tip_dof = tip * DOF_PER_NODE + axis;
                incidence[tip] == 1 && incidence[joint] > 1 && tip_dof != rest
                    && !fixed[tip_dof] && ground[tip] == 0.
            });
            if let Some((tip, joint)) = side {
                joints[joint].free_tips.push(tip * DOF_PER_NODE + axis);
                continue;
            }
            for t in block {
                if t.row % DOF_PER_NODE == axis && t.row != t.col && t.value != 0. {
                    joints[t.row / DOF_PER_NODE].neighbours.push((t.col, -t.value, member));
                }
            }
        }
        Some(joints)
    }
}

impl AxialRun {
    // Why: Without intermediate springs, the free extension divided by compliance gives the thrust at the seat.
    fn thrust(
        &self, axis: usize, spans: &[&FrameElement], loads: &[f64], mut net: ExactAccumulator,
    ) -> Option<f64> {
        use super::{checked_product, checked_quotient};

        let rigidity = |m: &FrameElement| checked_product(m.section.elastic_modulus, m.section.area).ok();
        let reference = rigidity(spans.first()?)?;
        let mut extension = ExactAccumulator::new();
        let mut compliance = ExactAccumulator::new();
        for (i, span) in spans.iter().enumerate().rev() {
            if let Some(station) = self.stations.get(i) {
                net.add(loads[station.dof]).ok()?;
                for &tip in &station.free_tips {
                    net.add(loads[tip]).ok()?;
                }
            }
            let (a, b) = (span.node_i.coordinates, span.node_j.coordinates);
            if (0..3).any(|k| k != axis && a[k] != b[k]) || a[axis] == b[axis] {
                return None;
            }
            let weight = checked_quotient(reference, rigidity(span)?).ok()?;
            // Why: Rounding a force sum or an end separation first can reverse a nearly balanced seat.
            let high = net.round().ok()?;
            net.add(-high).ok()?;
            let low = net.round().ok()?;
            net.add(high).ok()?;
            for x in [a[axis].max(b[axis]), -a[axis].min(b[axis])] {
                compliance.add_product(weight, x).ok()?;
                for part in [high, low] {
                    extension.add_product(checked_product(weight, part).ok()?, x).ok()?;
                }
            }
        }
        checked_quotient(extension.round().ok()?, compliance.round().ok()?).ok()
    }
}

impl TranslationBalance {
    fn shift(&self, free: &[usize], u: &mut [f64], low: &mut [f64]) -> Result<(), StructuralError> {
        let target = super::checked_quotient(self.load, self.stiffness)?;
        let shift = [target, -u[self.dof], -low[self.dof]];
        for &i in free {
            if i % DOF_PER_NODE == self.dof % DOF_PER_NODE {
                add(&mut u[i], &mut low[i], &shift)?;
            }
        }
        Ok(())
    }

    // Why: Intermediate loads and springs can change the thrust along a straight feed.
    pub(crate) fn axial_rest(
        rest: usize,
        fixed: &[bool],
        terms: &[StiffnessContribution],
        force: &[f64],
        springs: &[(usize, f64)],
        elements: &[FrameElement],
    ) -> Option<Self> {
        use super::{checked_product, checked_quotient};

        let axis = rest % DOF_PER_NODE;
        if axis >= 3 || fixed[rest]
            || !terms.iter().any(|t| t.row == rest && t.col % DOF_PER_NODE >= 3
                && t.col / DOF_PER_NODE != rest / DOF_PER_NODE && !fixed[t.col] && t.value != 0.0)
        {
            return None;
        }
        // Why: Identify the member load path before adding each spring to its own equation.
        let (members, diagonals) = terms.split_at(terms.len().checked_sub(springs.len())?);
        let mut ground = vec![0.; force.len() / DOF_PER_NODE];
        for (term, &(i, k)) in diagonals.iter().zip(springs) {
            if term.row != i || term.col != i || term.value != k || k <= 0. {
                return None;
            }
            if i % DOF_PER_NODE == axis {
                let s = &mut ground[i / DOF_PER_NODE];
                *s = checked_value(*s + k).ok()?;
            }
        }
        let mut balance = Self::sum_axis(axis, fixed, members, force, None, false)?;
        let at_seat = std::mem::take(&mut ground[rest / DOF_PER_NODE]);
        let mut run = AxialRun { stations: Vec::new(), loaded: false };
        if balance.dof != rest {
            let mut bases = (axis..force.len()).step_by(DOF_PER_NODE).filter(|&i| fixed[i]);
            let base = bases.next()?;
            if bases.next().is_some() || !fixed[base - axis..base - axis + DOF_PER_NODE].iter().all(|&b| b) {
                return None;
            }
            let mut joints = FeedJoint::collect(rest, fixed, &ground, elements, members)?;
            let mut spans = Vec::new();
            let mut previous = base;
            let mut transmitted = 0.;
            let mut included = fixed.to_vec();
            let mut sprung = false;
            while balance.dof != rest {
                let d = balance.dof;
                let joint = &mut joints[d / DOF_PER_NODE];
                let [a, b] = joint.neighbours.as_slice() else { return None };
                let (incoming, &(next, k, member)) = if a.0 == previous {
                    (a, b)
                } else if b.0 == previous {
                    (b, a)
                } else {
                    return None;
                };
                if next % DOF_PER_NODE != axis || included[next] || k <= 0. {
                    return None;
                }
                if spans.is_empty() {
                    spans.push(incoming.2);
                }
                spans.push(member);
                included[d] = true;
                let free_tips = std::mem::take(&mut joint.free_tips);
                let spring = std::mem::take(&mut ground[d / DOF_PER_NODE]);
                let mut applied = ExactAccumulator::new();
                applied.add(transmitted).ok()?;
                applied.add(force[d]).ok()?;
                for &tip in &free_tips {
                    included[tip] = true;
                    applied.add(force[tip]).ok()?;
                }
                let load = applied.round().ok()?;
                run.loaded |= spring != 0. || !free_tips.is_empty() || force[d] != 0.;
                sprung |= spring != 0.;
                // Why: Scaling avoids overflow in the sum and product of the two stiffnesses.
                let left = checked_value(balance.stiffness + spring).ok()?;
                let scale = left.max(k);
                let denominator = 1. + checked_quotient(left.min(k), scale).ok()?;
                let fraction = checked_quotient(checked_quotient(k, scale).ok()?, denominator).ok()?;
                let offset = checked_quotient(checked_quotient(load, scale).ok()?, denominator).ok()?;
                run.stations.push(AxialStation { dof: d, next, fraction, offset, free_tips });
                transmitted = checked_product(load, fraction).ok()?;
                balance.stiffness = checked_quotient(left.min(k), denominator).ok()?;
                previous = d;
                balance.dof = next;
            }
            let mut net = ExactAccumulator::new();
            for i in (axis..force.len()).step_by(DOF_PER_NODE).filter(|&i| !included[i]) {
                net.add(force[i]).ok()?;
            }
            balance.load = if run.loaded && !sprung {
                run.thrust(axis, &spans, force, net)?
            } else {
                net.add(transmitted).ok()?;
                net.round().ok()?
            };
        }
        if balance.load == 0. || ground.iter().any(|&k| k != 0.) {
            return None;
        }
        run.loaded |= at_seat != 0.;
        balance.stiffness = checked_value(balance.stiffness + at_seat).ok()?;
        balance.axial_run = Some(run);
        Some(balance)
    }

    pub(super) fn sensitive_stiffness(rcond: f64) -> bool {
        rcond < f64::EPSILON.sqrt()
    }

    // Why: The sensitive-frame interpolation already handles a feed without intermediate actions.
    pub(crate) fn selected(balances: &[Self], rcond: f64) -> &[Self] {
        if Self::sensitive_stiffness(rcond) && balances.iter().any(|b| b.axial_run.as_ref().is_some_and(|run| !run.loaded)) {
            &[]
        } else {
            balances
        }
    }

    // Why: Without a fixed base, sensitivity may come from a ground spring alone.
    pub(crate) fn for_frame(
        balances: Vec<Self>,
        elements: &[FrameElement],
        fixed: &[bool],
    ) -> Option<Vec<Self>> {
        if !balances.is_empty() {
            return Some(balances);
        }
        let links: Vec<_> = elements.iter().map(|e| [e.node_i.index, e.node_j.index]).collect();
        let bodies = crate::rigid_body::objective_sub_bodies(fixed.len() / DOF_PER_NODE, &links).ok()?;
        let clamped = |&node: &usize| {
            let offset = node * DOF_PER_NODE;
            fixed[offset..offset + DOF_PER_NODE].iter().all(|&held| held)
        };
        bodies.iter().all(|nodes| nodes.iter().any(clamped)).then_some(balances)
    }

    // Why: A common translation z changes just coordinate d if Kz = k e_d and z'K = k e_d' on the non-base block.
    pub(crate) fn from_terms(
        axis: usize,
        fixed: &[bool],
        terms: &[StiffnessContribution],
        force: &[f64],
        ledger: Option<&AssembledForce>,
    ) -> Option<Self> {
        Self::sum_axis(axis, fixed, terms, force, ledger, true)
    }

    pub(crate) fn stationary_clearance(
        seat: usize, fixed: &[bool], terms: &[StiffnessContribution], force: &[f64],
    ) -> Option<Self> {
        let axis = seat % DOF_PER_NODE;
        if axis >= 3 {
            return None;
        }
        let balance = Self::sum_axis(axis, fixed, terms, force, None, false)?;
        // Why: A guide on the return can carry transverse forces but cannot take the free axial thrust.
        let guided = fixed.chunks_exact(DOF_PER_NODE)
            .any(|held| !held[axis] && held[..3].iter().any(|v| *v));
        (balance.dof == seat && (balance.load == 0. || guided)).then_some(balance)
    }

    fn sum_axis(
        axis: usize,
        fixed: &[bool],
        terms: &[StiffnessContribution],
        force: &[f64],
        ledger: Option<&AssembledForce>,
        require_coupling: bool,
    ) -> Option<Self> {
        use crate::exact_sum::exact_rounded_sum;
        let on_axis = |d: usize| d % DOF_PER_NODE == axis;
        // Why: This independent shift addresses coupling between translations. Rotation can still need relative motion.
        let transverse = |col: usize| col % DOF_PER_NODE < 3 && !on_axis(col);
        if require_coupling && !terms
            .iter()
            .any(|t| t.value != 0.0 && on_axis(t.row) && transverse(t.col) && !fixed[t.row] && !fixed[t.col])
        {
            return None;
        }
        let mut columns = vec![Vec::new(); force.len()];
        let mut rows = vec![Vec::new(); force.len()];
        let mut coupled = vec![false; force.len()];
        for term in terms {
            if term.value == 0.0 || fixed[term.row] || fixed[term.col] {
                continue;
            }
            if on_axis(term.row) {
                coupled[term.row] |= transverse(term.col);
                columns[term.col].push(term.value);
            }
            if on_axis(term.col) {
                rows[term.row].push(term.value);
            }
        }
        let mut independent = None;
        for (d, (row, col)) in rows.into_iter().zip(columns).enumerate() {
            if row.is_empty() && col.is_empty() {
                continue;
            }
            let k = exact_rounded_sum(col).ok()?;
            if exact_rounded_sum(row).ok()? != k {
                return None;
            }
            if k != 0.0 {
                if independent.is_some() || k < 0.0 || !on_axis(d) || (require_coupling && !coupled[d]) {
                    return None;
                }
                independent = Some((d, k));
            }
        }
        let (dof, stiffness) = independent?;
        // Why: An external spring can give the same diagonal without transmitting a force through a member to the base.
        let to_base = terms.iter().filter(|t| t.row == dof && fixed[t.col] && on_axis(t.col));
        if exact_rounded_sum(to_base.map(|t| t.value)).ok()? == 0.0 {
            return None;
        }
        let mut load = ExactAccumulator::new();
        for d in (axis..force.len()).step_by(DOF_PER_NODE).filter(|&d| !fixed[d]) {
            match ledger {
                Some(ledger) => ledger.accumulate_dof(d, &mut load, false),
                None => load.add(force[d]),
            }
            .ok()?;
        }
        Some(Self {
            axial_run: None,
            dof,
            stiffness,
            load: load.round().ok()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::open_pipe_stress_nonlinear_integration::structural_adapter::AssemblyEvidence;
    use crate::{FrameNode, FrameSection, UX};

    #[test]
    fn work_quotient_keeps_even_midpoints_and_rejects_range_loss() {
        let unit = work_product(&[1.0], &[]).unwrap();
        for sign in [1.0, -1.0] {
            for (lower, even) in [(1.0, 1.0), (1.0_f64.next_up(), 1.0_f64.next_up().next_up())] {
                let mut work = ExactAccumulator::new();
                work.add(sign * lower).unwrap();
                work.add(sign * 2.0_f64.powi(-53)).unwrap();
                assert_eq!(work_quotient(&work, &unit), Some(sign * even));
            }
        }
        let mut work = ExactAccumulator::new();
        assert_eq!(work_quotient(&work, &unit), Some(0.0));
        work.add(f64::MIN_POSITIVE).unwrap();
        assert!(work_quotient(&work, &work_product(&[2.0], &[]).unwrap()).is_none());
        work.add(f64::MAX).unwrap();
        assert!(work_quotient(&work, &work_product(&[0.5], &[]).unwrap()).is_none());
    }

    #[test]
    fn end_work_uses_the_original_terms_and_an_unbroken_bending_plane() {
        let section = FrameSection::new(16.0, 8.0, 1.0, 1.0, 1.0, 2.0).unwrap();
        let node = |n, x| FrameNode::new(n, [x, 0.0, 0.0]).unwrap();
        let element = |a, b| FrameElement::new(a, b, section, [0.0, 0.0, 1.0]).unwrap();
        let (root, mid, tip) = (node(0, 0.0), node(1, 1.0), node(2, 2.0));
        let mut ledger = crate::load_ledger::LoadLedger::new();
        ledger.push("tip", 14, -6.0);
        ledger.push_product("extra", 14, -0.5, 2.0_f64.powi(-52));
        let ledger = ledger.finish(18).unwrap();
        assert_eq!(ledger.values()[14], -6.0);
        let action = |frames: &[FrameElement], fixed: &[usize]| {
            EndBalance::bending(frames, fixed, &[], &ledger, 14, -1.0, true, false)
        };
        let fixed = [2, 4];
        let frames = [element(mid, root), element(tip, mid)];
        let trial = action(&frames, &fixed).unwrap();
        assert_eq!(trial.reaction, 2.0_f64.powi(-53));
        assert_eq!(trial.released, trial.ground);
        assert!(trial.opening < 0.0);
        assert_eq!(action(&[element(root, tip)], &fixed).unwrap().reaction, trial.reaction);
        assert_eq!(action(&frames, &[2, 4, 16]).unwrap().reaction, -18.0);
        assert!(action(&frames, &[2]).is_none());
        assert!(action(&frames, &[2, 4, 8]).is_none());
        assert!(action(&[frames[0], frames[1], frames[0]], &fixed).is_none());
        let mut changed = frames.clone();
        changed[0].section.elastic_modulus = 17.0;
        assert!(action(&changed, &fixed).is_none());
        let mut changed = frames.clone();
        changed[0].node_i.coordinates[1] = 0.125;
        assert!(action(&changed, &fixed).is_none());
        let mut changed = frames.clone();
        for member in &mut changed {
            member.section.beam_theory = crate::BeamTheory::Timoshenko { shear_area: 0.5 };
        }
        assert!(action(&changed, &fixed).is_none());
    }

    #[test]
    fn trial_work_must_outweigh_the_loads_before_changing_refinement() {
        let drives = |gap: f64, reaction: f64| {
            gap_drives_trial(
                &[0., -2., 0., 1., 0., 0.],
                &[gap, 3., 0., 2., 0., 0.],
                &[(0, gap)],
                &[-reaction, 0., 0., 0., 0., 0.],
            ).unwrap()
        };
        // Why: The contributions of the force and moment oppose one another but both affect rounding.
        assert!(!drives(2., 4.));
        assert!(!drives(2., -5.));
        assert!(drives(2., 5.));
        assert!(drives(-2., -5.));
    }

    #[test]
    fn a_ground_spring_is_not_an_axial_member_feeding_an_overhang() {
        // Why: Matching the spring stiffness to AB isolates the difference in the load path.
        let section = FrameSection::new(200e9, 80e9, 0.01, 1e-5, 1e-5, 2e-5).unwrap();
        let a = FrameNode::new(0, [-10., 0., 0.]).unwrap();
        let b = FrameNode::new(1, [0., 0., 0.]).unwrap();
        let c = FrameNode::new(2, [3., 4., 0.]).unwrap();
        let span = |i, j| FrameElement::new(i, j, section, [0., 0., 1.]).unwrap();
        let mut fixed = [false; 3 * DOF_PER_NODE];
        fixed[..DOF_PER_NODE].fill(true);
        let mut load = [0.; 3 * DOF_PER_NODE];
        load[2 * DOF_PER_NODE + UX] = 25.;
        let balance = |elements: &[FrameElement], springs: &[(usize, f64)]| {
            let assembly = AssemblyEvidence::new(3, elements, &[], &[], springs).unwrap();
            TranslationBalance::from_terms(UX, &fixed, &assembly.contributions, &load, None)
        };
        let member = balance(&[span(a, b), span(b, c)], &[]).unwrap();
        assert_eq!((member.dof, member.load), (DOF_PER_NODE + UX, 25.));
        assert!(balance(&[span(b, c)], &[(member.dof, member.stiffness)]).is_none());
    }

    #[test]
    fn relative_refinement_needs_a_moving_tip_and_an_adjacent_span() {
        let section = FrameSection::new(200e9, 80e9, 0.01, 1e-5, 1e-5, 2e-5).unwrap();
        let node = |n, x, y| FrameNode::new(n, [x, y, 0.]).unwrap();
        let a = node(0, 0., 0.);
        let b = node(1, 3., 0.);
        let c = node(2, 3., 0.005);
        let d = node(3, 6., 0.005);
        let span = |i, j| FrameElement::new(i, j, section, [0., 0., 1.]).unwrap();
        let free = (DOF_PER_NODE..3 * DOF_PER_NODE).collect::<Vec<_>>();
        let coupled = |elements: &[FrameElement], free: &[usize]| {
            let assembly = AssemblyEvidence::new(4, elements, &[], &[], &[]).unwrap();
            ContactFrame {
                elements,
                terms: &assembly.contributions,
                repeated_contact: false,
                only_if_stalled: false,
                balances: &[],
                springs: &[],
                ledger: None,
            }.coupled_overhang(free, 4 * DOF_PER_NODE)
        };
        assert!(coupled(&[span(a, b), span(b, c)], &free));
        assert!(coupled(&[span(c, b), span(b, a)], &free));
        assert!(!coupled(&[span(b, c)], &free));
        assert!(!coupled(&[span(a, b), span(b, c), span(c, d)], &free));
        assert!(!coupled(&[span(a, b), span(b, c)], &free[..DOF_PER_NODE]));
    }

    #[test]
    fn a_clamp_on_a_separate_body_cannot_stabilize_a_spring_base() {
        let section = FrameSection::new(200e9, 80e9, 0.01, 1e-5, 1e-5, 2e-5).unwrap();
        let node = |n| FrameNode::new(n, [n as f64, 0., 0.]).unwrap();
        let span = |i, j| FrameElement::new(node(i), node(j), section, [0., 0., 1.]).unwrap();
        let elements = [span(0, 1), span(1, 2), span(3, 4)];
        let mut fixed = [false; 5 * DOF_PER_NODE];
        fixed[..DOF_PER_NODE].fill(true);
        fixed[3 * DOF_PER_NODE..4 * DOF_PER_NODE].fill(true);
        assert!(TranslationBalance::for_frame(vec![], &elements, &fixed).is_some());
        for dof in 0..DOF_PER_NODE {
            fixed[dof] = false;
            assert!(TranslationBalance::for_frame(vec![], &elements, &fixed).is_none());
            fixed[dof] = true;
        }
    }
}
