//! An explicit shear modulus retains its own stress unit, separately from a Poisson ratio.
#[path = "support/native.rs"]
pub mod native;
use native::*;
#[test]
fn changing_an_independent_shear_modulus_preserves_the_other_answers() {
    trial(|t| {
        let e = t.row("material").fields["elastic_modulus"].clone();
        for bad in [
            q(0., "GPa"),
            q(-1., "Pa"),
            q(70., "mm"),
            json!(70.),
            json!({"value":70.}),
        ] {
            t.reject(fields("material", "material", json!({"shear_modulus":bad})));
        }
        t.apply(fields(
            "material",
            "material",
            json!({"shear_modulus":q(79800.,"MPa")}),
        ));
        t.quantity("material", "shear_modulus", 79800., "MPa");
        assert_eq!(t.row("material").fields["elastic_modulus"], e);
        t.apply(t.example("create_material"));
        assert!(t.row("steel").entered("shear_modulus").is_none());
        t.apply(fields(
            "material",
            "steel",
            json!({"shear_modulus":q(70.,"GPa")}),
        ));
        t.quantity("steel", "shear_modulus", 70., "GPa");
        t.quantity("steel", "poisson_ratio", 0.3, "1");
        assert_eq!(
            t.row("steel").text("constitutive_basis"),
            Some("homogeneous_isotropic_E_nu_v1")
        );
    });
}
