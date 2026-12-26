//! Source-faithful product producers for K-D5's intended loads.
use super::*;
use open_pipe_stress_frame_kernel::structural::{
    CoefficientPrimitive, EigenstrainPrimitive, ExpansionLawPrimitive, FitPrimitive,
    IntensityPrimitive, LoadFormula, LoadPrimitive, LoadSummandIdentity, MassPrimitive,
    ThermalPointPrimitive, ThermalPrimitive,
};

pub(super) fn constant_alpha(alpha: f64, dt: f64) -> EigenstrainPrimitive {
    EigenstrainPrimitive {
        thermal: ThermalPrimitive::ConstantAlphaInterval {
            coefficient_per_kelvin: alpha,
            temperature_change_kelvin: dt,
        },
        fit: FitPrimitive::None,
    }
}
pub(super) fn eigenstrain(
    thermal: &case_state::thermal::ThermalInput,
    fit: case_state::thermal::FitInput,
) -> EigenstrainPrimitive {
    use case_state::thermal::{
        CoefficientData as C, FitInput as F, NormalizedExpansionLaw as L, ThermalInput as T,
    };
    let points = |p: &[case_state::thermal::ThermalPoint]| {
        p.iter()
            .map(|p| ThermalPointPrimitive {
                temperature_kelvin: p.temperature_kelvin,
                value: p.value,
            })
            .collect()
    };
    let law = |l: &L| match l {
        L::EngineeringSecant { datum_kelvin, data } => ExpansionLawPrimitive::EngineeringSecant {
            datum_kelvin: *datum_kelvin,
            data: match data {
                C::Constant(c) => CoefficientPrimitive::Constant(*c),
                C::Table(p) => CoefficientPrimitive::Table(points(p)),
            },
        },
        L::EngineeringDilation {
            datum_kelvin,
            points: p,
        } => ExpansionLawPrimitive::EngineeringDilation {
            datum_kelvin: *datum_kelvin,
            points: points(p),
        },
        L::DifferentialPerDatumLength {
            datum_kelvin,
            points: p,
        } => ExpansionLawPrimitive::DifferentialPerDatumLength {
            datum_kelvin: *datum_kelvin,
            points: points(p),
        },
        L::LogarithmicPerCurrentLength {
            datum_kelvin,
            points: p,
        } => ExpansionLawPrimitive::LogarithmicPerCurrentLength {
            datum_kelvin: *datum_kelvin,
            points: points(p),
        },
    };
    EigenstrainPrimitive {
        thermal: match thermal {
            T::UnchangedReference => ThermalPrimitive::UnchangedReference,
            T::ExplicitIntervalStrain { strain } => {
                ThermalPrimitive::ExplicitIntervalStrain { strain: *strain }
            }
            T::ConstantAlphaInterval {
                coefficient_per_kelvin,
                temperature_change_kelvin,
            } => ThermalPrimitive::ConstantAlphaInterval {
                coefficient_per_kelvin: *coefficient_per_kelvin,
                temperature_change_kelvin: *temperature_change_kelvin,
            },
            T::FreeLengthState {
                installation_kelvin,
                operating_kelvin,
                law: l,
            } => ThermalPrimitive::FreeLengthState {
                installation_kelvin: *installation_kelvin,
                operating_kelvin: *operating_kelvin,
                law: law(l),
            },
        },
        fit: match fit {
            F::None => FitPrimitive::None,
            F::EngineeringStrain { strain } => FitPrimitive::EngineeringStrain { strain },
            F::NaturalLengthChange {
                change_m,
                reference_length_m,
            } => FitPrimitive::NaturalLengthChange {
                change_m,
                reference_length_m,
            },
        },
    }
}

/// Complete producer-source enumeration, before collecting the supplied primitives.
/// Keeping this source list separate from the supplied vector makes an omitted
/// or duplicated supplied summand disagree with its original manifest.
pub(super) struct Summand {
    pub identity: LoadSummandIdentity,
    pub local_row: usize,
    pub formula: LoadFormula,
}
pub(super) fn summand(
    family: &str,
    source: &str,
    ordinal: usize,
    local_row: usize,
    formula: LoadFormula,
) -> Summand {
    Summand {
        identity: LoadSummandIdentity {
            family: family.into(),
            source: source.into(),
            ordinal,
        },
        local_row,
        formula,
    }
}
pub(super) fn attach(ledger: &mut LoadLedger, term_index: usize, sources: Vec<Summand>) {
    // Why: Both certified publication and confirmation consume the source operands.
    if crate::off(crate::Step::CertifiedPublication) && crate::off(crate::Step::ConfirmedState) {
        return;
    }
    // The expected manifest comes from the complete source enumeration. It is
    // installed before the distinct supplied-primitive collection starts.
    let expected = sources
        .iter()
        .map(|source| {
            LoadPrimitive {
                term_index,
                identity: source.identity.clone(),
                local_row: source.local_row,
                formula: source.formula.clone(),
                force_scale_exponent: 0,
            }
            .closure_entry()
        })
        .collect();
    assert!(ledger.set_closure_manifest(term_index, expected));
    #[cfg_attr(not(test), allow(unused_mut))]
    let mut supplied: Vec<LoadPrimitive> = sources
        .into_iter()
        .map(|source| LoadPrimitive {
            term_index,
            identity: source.identity,
            local_row: source.local_row,
            formula: source.formula,
            force_scale_exponent: 0,
        })
        .collect();
    #[cfg(test)]
    supplied_mutant::apply(term_index, &mut supplied);
    for primitive in supplied {
        ledger.attach_load_primitive(primitive);
    }
}

/// Test-only mutants of the supplied primitive collection (never of the
/// expected manifest, which is installed first): K-D5 Design section 7,
/// "The closure" mutants on the integrated producer.
#[cfg(test)]
pub(super) mod supplied_mutant {
    use super::LoadPrimitive;
    use std::cell::RefCell;

    /// Returns true when it mutated this term's supplied primitives; it is
    /// then disarmed, so exactly one term is mutated per ledger.
    pub(crate) type Mutant = Box<dyn Fn(usize, &mut Vec<LoadPrimitive>) -> bool>;
    thread_local! {
        static MUTANT: RefCell<Option<Mutant>> = const { RefCell::new(None) };
        static APPLIED: RefCell<Option<usize>> = const { RefCell::new(None) };
    }
    pub(crate) fn arm(mutant: Mutant) {
        MUTANT.with(|m| *m.borrow_mut() = Some(mutant));
        APPLIED.with(|a| *a.borrow_mut() = None);
    }
    /// Disarms and returns the mutated term, if any.
    pub(crate) fn disarm() -> Option<usize> {
        MUTANT.with(|m| *m.borrow_mut() = None);
        APPLIED.with(|a| a.borrow_mut().take())
    }
    pub(super) fn apply(term_index: usize, supplied: &mut Vec<LoadPrimitive>) {
        if APPLIED.with(|a| a.borrow().is_some()) {
            return;
        }
        let hit = MUTANT.with(|m| m.borrow().as_ref().is_some_and(|mutant| mutant(term_index, supplied)));
        if hit {
            APPLIED.with(|a| *a.borrow_mut() = Some(term_index));
        }
    }
}
/// A test-only replacement of the contents operand that
/// [`intensity`] gives a hydrostatic test case's generated self-weight.
#[cfg(test)]
pub(crate) mod contents_operand_mutant {
    use std::cell::RefCell;
    thread_local! {
        static OPERAND: RefCell<Option<f64>> = const { RefCell::new(None) };
    }
    pub(crate) fn arm(operand: f64) {
        OPERAND.with(|o| *o.borrow_mut() = Some(operand));
    }
    pub(crate) fn disarm() {
        OPERAND.with(|o| *o.borrow_mut() = None);
    }
    pub(super) fn apply(contents_density: &mut f64) {
        if let Some(operand) = OPERAND.with(|o| *o.borrow()) {
            *contents_density = operand;
        }
    }
}
pub(super) fn attach_last(ledger: &mut LoadLedger, source: Summand) {
    attach(ledger, ledger.term_count() - 1, vec![source]);
}

// Why: The kernel needs the additional bore deduction after mill tolerance, zero for dry nominal mass only.
fn mass(section: &PipeSectionInput, exact: bool) -> MassPrimitive {
    MassPrimitive {
        outer_diameter: section.outside_diameter.value,
        wall_thickness: section.wall_thickness.value,
        mill_tolerance: section.mill_tolerance.as_ref().map_or(0.0, |q| q.value),
        pipe_density: section.material_density.as_ref().map_or(0.0, |q| q.value),
        contents_density: section.contents_density.as_ref().map_or(0.0, |q| q.value),
        insulation_thickness: section
            .insulation_thickness
            .as_ref()
            .map_or(0.0, |q| q.value),
        insulation_density: section.insulation_density.as_ref().map_or(0.0, |q| q.value),
        corrosion_allowance: if section.specifies_nominal_wall() && section.corrosion_allowance.is_none() {
            Some(0.0)
        } else if exact {
            section.corrosion_allowance.as_ref().map(|q| q.value)
        } else {
            None
        },
    }
}
/// A generated self-weight record's mass operands: its
/// `normalized_dependencies`, the generator's own SI operands. Applied-weight
/// validation compares these by JSON value equality with normalized
/// `mass_inputs` and recomputes `mass_kg_per_m` and the generated payload.
/// These comparisons do not distinguish signed zero. `mass_inputs` retain
/// authored units and are never read here. A dependency set
/// that does not parse, lacks a member or holds a non-SI unit gives NaN
/// operands, so the check fails closed with its named reason.
fn recorded_mass(evidence: &serde_json::Value) -> MassPrimitive {
    const LENGTHS: [&str; 5] = [
        "outside_diameter",
        "wall_thickness",
        "mill_tolerance",
        "insulation_thickness",
        "corrosion_allowance",
    ];
    const DENSITIES: [&str; 3] = ["material_density", "contents_density", "insulation_density"];
    let exact = evidence["mass_method"] == self_weight::EXACT_MASS_METHOD;
    let section = evidence["normalized_dependencies"].as_object().and_then(|dependencies| {
        let mut section = dependencies.clone();
        section.remove("section_ref")?;
        let si = |names: &[&str], dimension| {
            let unit = canonical_unit(dimension).map(|unit| unit.definition().symbol);
            names.iter().all(|name| match section.get(*name) {
                Some(serde_json::Value::Null) => !(exact && *name == "corrosion_allowance"),
                Some(quantity) => unit.is_some_and(|unit| quantity["unit"] == unit),
                None => !exact && *name == "corrosion_allowance",
            })
        };
        if !si(&LENGTHS, Dimension::Length) || !si(&DENSITIES, Dimension::Density) {
            return None;
        }
        serde_json::from_value::<PipeSectionInput>(serde_json::Value::Object(section))
            .ok()
            .filter(|section| section.material_density.is_some())
    });
    section.map_or(
        MassPrimitive {
            outer_diameter: f64::NAN,
            wall_thickness: f64::NAN,
            mill_tolerance: f64::NAN,
            pipe_density: f64::NAN,
            contents_density: f64::NAN,
            insulation_thickness: f64::NAN,
            insulation_density: f64::NAN,
            corrosion_allowance: exact.then_some(f64::NAN),
        },
        |section| mass(&section, exact),
    )
}
pub(super) fn intensity(
    model: &PreviewModel,
    load: &open_pipe_stress_primitive_loads::ElementUniformLoadContribution,
    case_id: &str,
) -> IntensityPrimitive {
    let axis = load.direction.dof_index();
    let mut direction = [0.0; 3];
    if axis < 3 {
        direction[axis] = 1.0;
    }
    let mut authored = direction.map(|d| d * load.magnitude.value);
    // Rotational distributed loads are already outside the admitted producer.
    if axis >= 3 {
        authored = [f64::NAN; 3];
    }
    let pipe = &model.pipe_segments[load.element_index];
    let factored = source_factor(model, case_id, &load.load_id);
    if let Some(case) = model.load_cases.iter().find(|case| case.id == case_id) {
        // W-16 slice c (§2): dispatch to the generator's operands only for a
        // load the generation produced; an authored id resembling the
        // generated prefix stays authored. The origin test is judged on the
        // effective case a load/reference-state document solves (DEL-05-01).
        if let Some(generation) = &case.equivalent_static {
            if is_generated_in_effective_case(model, case, &load.load_id, Some("seismic")) {
                if let Some(seismic) = &generation.seismic {
                    let coefficient = [
                        &seismic.g_factor_x,
                        &seismic.g_factor_y,
                        &seismic.g_factor_z,
                    ][axis]
                        .as_ref()
                        .map_or(f64::NAN, |q| q.value);
                    return IntensityPrimitive::Seismic {
                        mass: mass(&pipe.section, pressure_runtime::is_exact(model)),
                        coefficient,
                        gravity: seismic
                            .gravity_acceleration
                            .as_ref()
                            .map_or(f64::NAN, |q| q.value),
                        direction,
                    };
                }
            }
            if is_generated_in_effective_case(model, case, &load.load_id, Some("wind")) {
                if let Some(wind) = &generation.wind {
                    return IntensityPrimitive::Wind {
                        pressure: wind.pressure.as_ref().map_or(f64::NAN, |q| q.value),
                        shape_factor: wind.shape_factor.as_ref().map_or(f64::NAN, |q| q.value),
                        outer_diameter: pipe.section.outside_diameter.value,
                        insulation_thickness: pipe
                            .section
                            .insulation_thickness
                            .as_ref()
                            .map_or(0.0, |q| q.value),
                        direction,
                    };
                }
            }
        }
        if let Some(primitive) = case
            .primitive_loads
            .iter()
            .find(|primitive| primitive.id == load.load_id)
        {
            if let Some(evidence) = primitive
                .provenance
                .as_deref()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
            {
                if evidence["method"] == self_weight::GENERATED_METHOD {
                    // This source provenance has already passed the applied-weight
                    // validation. A manual override is an authored intensity.
                    let mut mass = recorded_mass(&evidence);
                    // DEL-05-01 REQ-014: a hydrostatic test case's generated
                    // self-weight is formed with the contents the model declares for
                    // it (`hydrostatic::declared_contents`, captured before the
                    // lowering, by a lookup separate from the resolution the solve
                    // applies), in place of the section's own. Every other operand
                    // stays the record's, and so does the gravity. A load the test
                    // contents entered (its evidence names them) with no declared
                    // contents has no intended contents: NaN, so the check fails.
                    let declared = model.declared_test_contents.iter().find(|item| item.case_id == case_id && item.load_id == load.load_id);
                    if declared.is_some() || evidence.get("test_contents").is_some() {
                        mass.contents_density = declared.map_or(f64::NAN, |item| self_weight::contents_density_operand(&item.contents_density));
                        #[cfg(test)]
                        contents_operand_mutant::apply(&mut mass.contents_density);
                    }
                    let gravity = evidence["normalized_acceleration_m_per_s2"]
                        .as_f64()
                        .unwrap_or(f64::NAN);
                    return if let Some((_, factor)) = factored {
                        IntensityPrimitive::Seismic {
                            mass,
                            coefficient: factor,
                            gravity,
                            direction,
                        }
                    } else {
                        IntensityPrimitive::SelfWeight {
                            mass,
                            gravity: direction.map(|d| d * gravity),
                        }
                    };
                }
            }
        }
    }
    if let Some((magnitude, factor)) = factored {
        IntensityPrimitive::Product {
            factors: vec![magnitude, factor],
            direction,
        }
    } else {
        IntensityPrimitive::Authored(authored)
    }
}

pub(super) fn member_source(member: &str, source: &str) -> String {
    format!("member:{}:{member}:{source}", member.len())
}

/// Omit only source states that are exactly unchanged. A rounded zero total
/// cannot authorize dropping nonzero thermal/fit source operands.
pub(super) fn has_eigen_source(
    thermal: &case_state::thermal::ThermalInput,
    fit: case_state::thermal::FitInput,
) -> bool {
    use case_state::thermal::{FitInput as F, ThermalInput as T};
    let thermal_zero = match thermal {
        T::UnchangedReference => true,
        T::ExplicitIntervalStrain { strain } => *strain == 0.0,
        T::ConstantAlphaInterval {
            coefficient_per_kelvin,
            temperature_change_kelvin,
        } => *coefficient_per_kelvin == 0.0 || *temperature_change_kelvin == 0.0,
        T::FreeLengthState {
            installation_kelvin,
            operating_kelvin,
            ..
        } => installation_kelvin == operating_kelvin,
    };
    let fit_zero = match fit {
        F::None => true,
        F::EngineeringStrain { strain } => strain == 0.0,
        F::NaturalLengthChange { change_m, .. } => change_m == 0.0,
    };
    !thermal_zero || !fit_zero
}

/// Natural-length fit uses the owning member's raw geometry at p; the
/// rounded length in the ordinary resolved load is never the intended operand.
pub(super) fn member_eigenstrain(
    strain: &EigenstrainPrimitive,
    pipe: &StraightPipeElement,
    bend: Option<&CurvedBendMacroBuild>,
) -> EigenstrainPrimitive {
    let mut source = strain.clone();
    if let FitPrimitive::NaturalLengthChange { change_m, .. } = source.fit {
        source.fit = if let Some(bend) = bend {
            FitPrimitive::NaturalLengthChangeCurved {
                change_m,
                arc: curved_formation_of(bend),
            }
        } else {
            FitPrimitive::NaturalLengthChangeStraight {
                change_m,
                coordinates_i: pipe.node_i.coordinates,
                coordinates_j: pipe.node_j.coordinates,
            }
        };
    }
    source
}

/// The complete authored source/factor pair, before the ordinary case fold.
pub(super) fn source_factor(
    model: &PreviewModel,
    case_id: &str,
    load_id: &str,
) -> Option<(f64, f64)> {
    if !case_state::is_load_state(model) {
        return None;
    }
    let case = model.load_cases.iter().find(|case| case.id == case_id)?;
    let state = case.analysis_state.value()?;
    let source = state
        .load_sources
        .iter()
        .find(|source| source.source_ref == load_id)?;
    let load = case
        .primitive_loads
        .iter()
        .find(|load| load.id == load_id)?;
    Some((load.magnitude.value, source.factor))
}
/// W-16 R-c (DEL-04-03 Design `pf-nonlinear-imposed-motion.md` §11.1): each
/// spring whose base moves by g adds the formed load fl(k·g) at its DOF, with
/// the `NodalProduct` (k, g) under the identity (`spring_base_motion`,
/// support id, 0). A g that compares equal to zero, of either sign, adds no
/// term: the case keeps its fixed-base ledger bit for bit.
pub(super) fn spring_base_motion(ledger: &mut LoadLedger, springs: &[SpringEntry], ground: &[f64]) {
    for (spring, &g) in springs.iter().zip(ground) {
        if g == 0.0 {
            continue;
        }
        let dof = spring.node_dof.global_index();
        let k = spring.stiffness.value;
        ledger.push_formed(&spring.support_id, dof, k * g, Formation::RoundedProduct { k: 1.0, a: k, b: g }, 0.0, false);
        attach_last(
            ledger,
            summand(
                "spring_base_motion",
                &spring.support_id,
                0,
                dof % 6,
                LoadFormula::NodalProduct { global_dof: dof, magnitude: k, factor: g },
            ),
        );
    }
}

/// Factored nodal values are formed products, while unscaled authored nodal
/// loads remain exact input terms under the normalized-input contract.
/// DEL-05-01: a generated seismic component force or moment is an exact
/// input term too, the stored value the rule gives, as the self-weight
/// plan's component wrench is. It is bound to its operands here: the rule
/// recomputed from the plan's converted operands
/// (`seismic_component::rule_value`) must equal the prepared value bit for
/// bit, or the term is not pushed and the case is refused by name
/// (`EQUIVALENT_STATIC_COMPONENT_VALUE_MISMATCH`) before its ledger is
/// finished.
pub(super) fn nodal(
    ledger: &mut LoadLedger,
    model: &PreviewModel,
    application: &LoadApplication,
    case_id: &str,
    node_count: usize,
    diagnostics: &mut Vec<crate::Diagnostic>,
) {
    for (ordinal, load) in application.nodal_loads.iter().enumerate() {
        if load.global_dof >= 6 * node_count {
            continue;
        }
        if let Some((magnitude, factor)) = source_factor(model, case_id, &load.load_id) {
            ledger.push_formed(
                &load.load_id,
                load.global_dof,
                load.value,
                Formation::RoundedProduct {
                    k: 1.0,
                    a: magnitude,
                    b: factor,
                },
                0.0,
                false,
            );
            attach_last(
                ledger,
                summand(
                    "nodal_product",
                    &load.load_id,
                    ordinal,
                    load.global_dof % 6,
                    LoadFormula::NodalProduct {
                        global_dof: load.global_dof,
                        magnitude,
                        factor,
                    },
                ),
            );
        } else {
            if let Some(rule) = crate::seismic_component::rule_value(model, case_id, &load.load_id) {
                if let Some(refusal) = crate::seismic_component::value_mismatch(case_id, &load.load_id, load.value, &rule) {
                    // The mismatched value is not pushed: the case is refused
                    // before its ledger is finished (`solve_prepared_load_case`).
                    diagnostics.push(refusal);
                    continue;
                }
            }
            ledger.push(&load.load_id, load.global_dof, load.value);
        }
    }
}
