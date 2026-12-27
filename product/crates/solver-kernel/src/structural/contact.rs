//! Refinement for a contact whose translation is fixed by a force resultant.
//! Use the original frame contributions and the selected factor. In particular,
//! summing a small diagonal into a stiff neighbour must not lose it again when
//! computing the correction.

use super::{
    checked_value, sum_range, ExactAccumulator, StiffnessContribution, StructuralError, TranslationBalance,
};
use crate::load_ledger::AssembledForce;
use crate::{element_dof_map, FrameElement, DOF_PER_NODE, ELEMENT_DOF};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ContactFrame<'a> {
    pub balances: &'a [TranslationBalance],
    pub elements: &'a [FrameElement],
    pub springs: &'a [(usize, f64)],
    pub ledger: Option<&'a AssembledForce>,
    pub terms: &'a [StiffnessContribution],
}

/// Preserve the part of the update below the spacing of the absolute
/// displacement until the relative member movement has been formed.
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

/// Express both ends relative to the rigid motion of end i, still in global
/// axes. At j this leaves (u_j - u_i) - theta_i cross (x_j - x_i), and
/// theta_j - theta_i. Round only after subtracting the rigid motion.
fn relative(element: &FrameElement, u: &[f64], low: &[f64]) -> Result<[f64; ELEMENT_DOF], StructuralError> {
    let i = element.node_i.index * DOF_PER_NODE;
    let j = element.node_j.index * DOF_PER_NODE;
    let mut motion = [0.0; ELEMENT_DOF];
    for axis in 0..DOF_PER_NODE {
        let mut delta = ExactAccumulator::new();
        for part in [u, low] {
            delta.add(part[j + axis]).map_err(sum_range)?;
            delta.add(-part[i + axis]).map_err(sum_range)?;
            if axis < 3 {
                let a = (axis + 1) % 3;
                let b = (axis + 2) % 3;
                // Expand the arm in the products so a coordinate difference
                // rounded at a large offset cannot leak into the deformation.
                for (point, sign) in [(element.node_j, -1.0), (element.node_i, 1.0)] {
                    delta
                        .add_product(sign * part[i + 3 + a], point.coordinates[b])
                        .map_err(sum_range)?;
                    delta
                        .add_product(-sign * part[i + 3 + b], point.coordinates[a])
                        .map_err(sum_range)?;
                }
            }
        }
        motion[DOF_PER_NODE + axis] = delta.round().map_err(sum_range)?;
    }
    Ok(motion)
}

impl ContactFrame<'_> {
    pub(super) fn motions(
        &self,
        free: &[usize],
        u: &mut [f64],
        low: &mut [f64],
    ) -> Result<Vec<[f64; ELEMENT_DOF]>, StructuralError> {
        // Change the common translation without changing a member's
        // relative motion. A held seat already has its prescribed value.
        for balance in self.balances {
            let d = balance.dof;
            if free.contains(&d) {
                let target = super::checked_quotient(balance.load, balance.stiffness)?;
                let shift = [target, -u[d], -low[d]];
                for &i in free {
                    if i % DOF_PER_NODE == d % DOF_PER_NODE {
                        add(&mut u[i], &mut low[i], &shift)?;
                    }
                }
            }
        }
        self.elements
            .iter()
            .map(|element| relative(element, u, low))
            .collect()
    }

    /// The equation for the correction has a residual as its load and zero
    /// movement at every prescribed coordinate. Neither the original loads
    /// nor the absolute translation targets apply to this increment.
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

    /// F minus the sum of the individual elastic actions. Reuse this
    /// balance for the support reactions with the opposite sign.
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
        // AssemblyEvidence records the full matrix in element order, then
        // one diagonal term per spring. There are no connector or arc blocks.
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

impl TranslationBalance {
    // z translates all rows along one axis together except the fixed base.
    // Require both z'K = k e_d' and Kz = k e_d on the non-base block. Then a
    // common translation corrects that equation alone, even for a skew member.
    pub(crate) fn from_terms(
        axis: usize,
        fixed: &[bool],
        terms: &[StiffnessContribution],
        force: &[f64],
        ledger: Option<&AssembledForce>,
    ) -> Option<Self> {
        use crate::exact_sum::exact_rounded_sum;
        let on_axis = |d: usize| d % DOF_PER_NODE == axis;
        // The lost terms couple different translations. A bending moment
        // coupling alone does not call for the extra correction.
        let transverse = |col: usize| col % DOF_PER_NODE < 3 && !on_axis(col);
        if !terms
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
                if independent.is_some() || k < 0.0 || !on_axis(d) || !coupled[d] {
                    return None;
                }
                independent = Some((d, k));
            }
        }
        let (dof, stiffness) = independent?;
        // The overhang exchanges its resultant through a member into a
        // restrained translation. A ground spring alone can give the same
        // row sum without that load path. It contributes only a diagonal.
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
    fn a_ground_spring_is_not_an_axial_member_feeding_an_overhang() {
        // The skew member and the resultant stiffness at B are identical.
        // Only the member AB transmits that resultant to the fixed base.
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
}
