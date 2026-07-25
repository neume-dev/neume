//! Complete finite-carrier checks for the ordinary category abstraction.

use neume_cat::instances::indiscrete_groupoid::{
    IndiscreteGroupoid, Mor as IndiscreteMor, Obj as IndiscreteObj,
};
use neume_cat::instances::plr_groupoid::{PlrGroupoid, PlrMor, Triad};
use neume_cat::laws::{CategoryValueRoundTrip, check_category_model};
use neume_cat::{Category, UnderlyingCategory};
use panproto_gat::ModelValue;

#[test]
fn indiscrete_groupoid_forgets_to_a_finite_category() {
    type CategoryModel = UnderlyingCategory<IndiscreteGroupoid<4>>;

    let objects = IndiscreteObj::<4>::carrier();
    let morphisms = IndiscreteMor::<4>::carrier();
    let violations =
        check_category_model::<CategoryModel>("underlying-indiscrete", &objects, &morphisms)
            .expect("finite model must be representable");

    assert!(
        violations.is_empty(),
        "underlying category violates laws: {violations:#?}"
    );
}

#[test]
fn plr_embeds_as_an_invertible_category_submodel() {
    type PlrCategory = UnderlyingCategory<PlrGroupoid>;

    let objects = Triad::carrier();
    let morphisms = PlrMor::carrier();
    let violations = check_category_model::<PlrCategory>("underlying-plr", &objects, &morphisms)
        .expect("PLR values must be representable");

    assert!(
        violations.is_empty(),
        "PLR underlying category violates laws: {violations:#?}"
    );
}

/// An indiscrete category with deliberately malformed identities.
#[derive(Debug, Default, Clone, Copy)]
struct BrokenIdentityCategory;

impl Category for BrokenIdentityCategory {
    type Obj = IndiscreteObj<2>;
    type Mor = IndiscreteMor<2>;

    fn src(&self, morphism: &Self::Mor) -> Self::Obj {
        IndiscreteObj(morphism.src)
    }

    fn tgt(&self, morphism: &Self::Mor) -> Self::Obj {
        IndiscreteObj(morphism.tgt)
    }

    fn id(&self, object: &Self::Obj) -> Self::Mor {
        // Wrong by construction: an identity must end where it starts.
        IndiscreteMor::new(object.0, (object.0 + 1) % 2)
    }

    fn compose(&self, first: &Self::Mor, second: &Self::Mor) -> Option<Self::Mor> {
        (first.tgt == second.src).then(|| IndiscreteMor::new(first.src, second.tgt))
    }
}

impl CategoryValueRoundTrip for BrokenIdentityCategory {
    fn obj_to_value(object: &Self::Obj) -> ModelValue {
        ModelValue::Int(i64::from(object.0))
    }

    fn obj_from_value(value: &ModelValue) -> Result<Self::Obj, String> {
        match value {
            ModelValue::Int(value) if (0..2).contains(value) => {
                Ok(IndiscreteObj::new(*value as u32))
            }
            other => Err(format!("expected object 0 or 1, got {other:?}")),
        }
    }

    fn mor_to_value(morphism: &Self::Mor) -> ModelValue {
        ModelValue::List(vec![
            ModelValue::Int(i64::from(morphism.src)),
            ModelValue::Int(i64::from(morphism.tgt)),
        ])
    }

    fn mor_from_value(value: &ModelValue) -> Result<Self::Mor, String> {
        let ModelValue::List(parts) = value else {
            return Err(format!("expected morphism pair, got {value:?}"));
        };
        let [ModelValue::Int(source), ModelValue::Int(target)] = parts.as_slice() else {
            return Err(format!("expected integer morphism pair, got {value:?}"));
        };
        if !(0..2).contains(source) || !(0..2).contains(target) {
            return Err(format!("morphism endpoint outside carrier: {value:?}"));
        }
        Ok(IndiscreteMor::new(*source as u32, *target as u32))
    }
}

#[test]
fn broken_finite_category_reports_named_identity_laws() {
    let objects = IndiscreteObj::<2>::carrier();
    let morphisms = IndiscreteMor::<2>::carrier();
    let violations =
        check_category_model::<BrokenIdentityCategory>("broken-identities", &objects, &morphisms)
            .expect("broken values remain representable");
    let names: Vec<&str> = violations
        .iter()
        .map(|violation| violation.equation.as_ref())
        .collect();

    assert!(names.contains(&"id_tgt"), "{violations:#?}");
    assert!(
        names.contains(&"left_id") || names.contains(&"right_id"),
        "{violations:#?}"
    );
}
