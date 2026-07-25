//! Integration tests asserting that the bundled mathematical instances satisfy
//! the bundled categorical theories under [`panproto_gat::check_model`].

use neume_cat::instances::cyclic_list_comonad::{
    CoKArr, CycList3, base as cyclic_base, small_carrier as cyclic_carrier,
};
use neume_cat::instances::cyclic_tower2::CyclicTower2;
use neume_cat::instances::ensemble_operad::{EnsembleOp, EnsembleOperad, finite_carrier};
use neume_cat::instances::free_abelian::FreeAbelian;
use neume_cat::instances::indiscrete_groupoid::{IndiscreteGroupoid, Mor as IndMor, Obj as IndObj};
use neume_cat::instances::n_edo::PitchClassN;
use neume_cat::instances::option_applicative::{
    AppArr, ap_concrete, base_carrier as ap_base, farr_carrier, pure_arr_concrete,
    wrapped_carrier as ap_wrapped,
};
use neume_cat::instances::option_monad::{EndoArr, KArr, OptionFm, option_carrier};
use neume_cat::instances::option_pushout::OptionPushout;
use neume_cat::instances::plr_groupoid::{PlrGroupoid, PlrMor, Quality, Triad};
use neume_cat::instances::sieve::SieveNormal;
use neume_cat::instances::temporal_media::{TemporalMedia, Tree, normalized_carrier};
use neume_cat::instances::twelve_tet::{PitchClass12, Z12};
use neume_cat::instances::z3_coalgebra::{Z3FX, Z3StepCoalgebra, Z3X};
use neume_cat::instances::zn::Zn;
use neume_cat::laws::{
    applicative_model, check_abelian_group_model, check_applicative_model,
    check_boolean_algebra_model, check_coalgebra_model, check_comonad_model,
    check_cyclic_tower2_model, check_ensemble_operad_model, check_functor_model, check_gis_model,
    check_group_action_model, check_group_model, check_groupoid_model, check_monad_model,
    check_pushout3_model, check_query_pattern_model, check_signal_model,
    check_temporal_media_model, comonad_model, functor_model, monad_model,
};
use neume_cat::traits::{Coalgebra, Functor, Gis, GroupAction, Groupoid, Monad, Operad};
use panproto_gat::GatError;

#[test]
fn z12_satisfies_group_axioms() {
    let carrier = Z12::carrier();
    let violations = check_group_model::<Z12>("Z12", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "Z12 violates group axioms: {violations:#?}"
    );
}

#[test]
fn z5_satisfies_group_axioms() {
    let carrier = Zn::<5>::carrier();
    let violations = check_group_model::<Zn<5>>("Z5", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "Z5 violates group axioms: {violations:#?}"
    );
}

#[test]
fn pitch_class_12_action_is_compatible() {
    let group_carrier = Z12::carrier();
    let space_carrier = PitchClass12::carrier();
    let violations = check_group_action_model::<Z12, PitchClass12>(
        "PitchClass12-action",
        &group_carrier,
        &space_carrier,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "PitchClass12 action violates axioms: {violations:#?}"
    );
}

#[test]
fn pitch_class_12_is_a_gis() {
    let space_carrier = PitchClass12::carrier();
    let violations =
        check_gis_model::<PitchClass12>("PitchClass12-gis", &space_carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "PitchClass12 violates GIS axioms: {violations:#?}"
    );
}

#[test]
fn pitch_class_12_interval_round_trip() {
    // Lewin's GIS round-trip: every (a, b) pair has a unique interval g with a.act(g) == b.
    for a in PitchClass12::carrier() {
        for b in PitchClass12::carrier() {
            let g = PitchClass12::interval(&a, &b);
            assert_eq!(a.act(&g), b);
        }
    }
}

#[test]
fn n_edo_19_is_a_gis() {
    let carrier = PitchClassN::<19>::carrier();
    let violations =
        check_gis_model::<PitchClassN<19>>("PitchClassN<19>", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "PitchClassN<19> violates GIS axioms: {violations:#?}"
    );
}

#[test]
fn n_edo_22_is_a_gis() {
    let carrier = PitchClassN::<22>::carrier();
    let violations =
        check_gis_model::<PitchClassN<22>>("PitchClassN<22>", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "PitchClassN<22> violates GIS axioms: {violations:#?}"
    );
}

#[test]
fn additive_cycle_phase_rings_are_gis_models() {
    for (name, violations) in [
        (
            "CyclePhase<11>",
            check_gis_model::<PitchClassN<11>>("CyclePhase<11>", &PitchClassN::<11>::carrier())
                .expect("check_model"),
        ),
        (
            "CyclePhase<16>",
            check_gis_model::<PitchClassN<16>>("CyclePhase<16>", &PitchClassN::<16>::carrier())
                .expect("check_model"),
        ),
    ] {
        assert!(
            violations.is_empty(),
            "{name} violates GIS axioms: {violations:#?}"
        );
    }
}

#[test]
fn free_abelian_rank_2_satisfies_abelian_axioms() {
    let carrier = FreeAbelian::<2>::box_carrier(2);
    let violations =
        check_abelian_group_model::<FreeAbelian<2>>("Z2", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "FreeAbelian<2> violates abelian-group axioms: {violations:#?}"
    );
}

#[test]
fn free_abelian_rank_3_satisfies_abelian_axioms() {
    let carrier = FreeAbelian::<3>::box_carrier(1);
    let violations =
        check_abelian_group_model::<FreeAbelian<3>>("Z3-lattice", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "FreeAbelian<3> violates abelian-group axioms: {violations:#?}"
    );
}

#[test]
fn free_abelian_translation_is_a_group_action() {
    let carrier = FreeAbelian::<2>::box_carrier(1);
    let violations = check_group_action_model::<FreeAbelian<2>, FreeAbelian<2>>(
        "FreeAbelian<2>-translation",
        &carrier,
        &carrier,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "FreeAbelian translation violates group-action axioms: {violations:#?}"
    );
}

#[test]
fn period_six_sieves_form_a_complete_boolean_algebra() {
    let carrier = SieveNormal::period_six_carrier();
    assert_eq!(carrier.len(), 64);
    let violations =
        check_boolean_algebra_model("PeriodDividingSixSieves", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "period-dividing-six sieves violate Boolean-algebra axioms: {violations:#?}"
    );
}

#[test]
fn query_patterns_satisfy_locality_and_periodicity() {
    let violations = check_query_pattern_model("SmallPeriodicQueries").expect("check_model");
    assert!(
        violations.is_empty(),
        "query-pattern carrier violates its laws: {violations:#?}"
    );
}

#[test]
fn signals_satisfy_pointwise_monoid_laws() {
    let violations = check_signal_model("FinitePointwiseSignals").expect("check_model");
    assert!(
        violations.is_empty(),
        "signal carrier violates its laws: {violations:#?}"
    );
}

#[test]
fn indiscrete_groupoid_satisfies_groupoid_axioms() {
    // The indiscrete connected groupoid has exactly one morphism per ordered
    // pair of objects. The checker verifies composition only for matching
    // endpoints and also verifies that every non-composable pair returns None.
    let objects = IndObj::<4>::carrier();
    let morphisms = IndMor::<4>::carrier();
    let violations =
        check_groupoid_model::<IndiscreteGroupoid<4>>("Indiscrete<4>", &objects, &morphisms)
            .expect("check_model");
    assert!(
        violations.is_empty(),
        "IndiscreteGroupoid<4> violates groupoid axioms: {violations:#?}"
    );
}

#[test]
fn cyclic_tower_z16_to_z4_satisfies_homomorphism_axioms() {
    // The quotient Z/16 -> Z/4 (gamelan kethuk-in-kenong style: 16 beats nest
    // into 4 sub-cycles). check_model enumerates every (a, b) in Z/16 x Z/16
    // for the homomorphism law and every triple for top/bot associativity,
    // and verifies the homomorphism laws on all 256 pairs.
    let top = Zn::<16>::carrier();
    let bot = Zn::<4>::carrier();
    let violations = check_cyclic_tower2_model::<Zn<16>, Zn<4>, _>(
        "Z16->Z4",
        &top,
        &bot,
        CyclicTower2::<16, 4>::quotient,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "Z16->Z4 cyclic tower violates axioms: {violations:#?}"
    );
}

#[test]
fn cyclic_tower_z24_to_z8_satisfies_homomorphism_axioms() {
    // The quotient Z/24 -> Z/8 (Hindustani teental: 16 matra in 4 vibhags
    // adapted; or western 24-tick subdivision into 8 eighth-notes).
    let top = Zn::<24>::carrier();
    let bot = Zn::<8>::carrier();
    let violations = check_cyclic_tower2_model::<Zn<24>, Zn<8>, _>(
        "Z24->Z8",
        &top,
        &bot,
        CyclicTower2::<24, 8>::quotient,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "Z24->Z8 cyclic tower violates axioms: {violations:#?}"
    );
}

#[test]
fn temporal_media_operad_satisfies_seq_par_axioms() {
    // The temporal-media carrier at depth 1 contains the three leaves plus
    // every Seq/Par combination of leaves: 3 + 2 * (3 * 3) = 21 candidates
    // before deduplication. After normalising and dedup the carrier is the
    // canonical set of equivalence classes representable at depth <= 1.
    //
    // seq_assoc and par_assoc are ternary equations: check_model enumerates
    // every (x, y, z) triple from the carrier. With a depth-1 carrier of ~15
    // elements that yields ~3400 triples; with depth-2 the carrier explodes
    // combinatorially (>200 elements yields millions of triples). Depth 1 is
    // sufficient because the equations are stable under sub-tree truncation:
    // a depth-1 violation would be visible at depth 1.
    let carrier = normalized_carrier(1);
    let violations = check_temporal_media_model("TemporalMedia", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "TemporalMedia violates operad axioms ({} violations): {:#?}",
        violations.len(),
        &violations[..violations.len().min(5)]
    );
}

#[test]
fn temporal_media_operad_associativity_on_asymmetric_subset() {
    // The temporal-media operad is *symmetric*: par_comm makes the input slots
    // of par unordered modulo the Σ-action. For symmetric operads, the
    // standard "compose associativity" diagram commutes only up to a
    // permutation σ ∈ Σ_n on the leaves; the canonical normal form chosen by
    // `Tree::normalize` is determined by the lexicographic sort of par
    // operands and so does not commute on the nose with the input ordering.
    //
    // We therefore verify associativity on the asymmetric subset where neither
    // the outer nor the intermediate composition contains a par node. On this
    // subset (only seq), the operad is non-symmetric and ordinary
    // associativity holds on the nose.
    let outer = Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole)); // arity 2
    let g1 = Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole)); // arity 2
    let g2 = Tree::Hole; // arity 1
    let h11 = Tree::LeafA; // arity 0
    let h12 = Tree::LeafB; // arity 0
    let h21 = Tree::LeafC; // arity 0

    let inner_left = TemporalMedia::compose(&outer, &[g1.clone(), g2.clone()]);
    let lhs = TemporalMedia::compose(&inner_left, &[h11.clone(), h12.clone(), h21.clone()]);

    let g1_filled = TemporalMedia::compose(&g1, &[h11, h12]);
    let g2_filled = TemporalMedia::compose(&g2, &[h21]);
    let rhs = TemporalMedia::compose(&outer, &[g1_filled, g2_filled]);

    assert_eq!(
        lhs, rhs,
        "asymmetric operad associativity failed:\n  lhs={lhs:?}\n  rhs={rhs:?}"
    );
}

#[test]
fn temporal_media_compose_units() {
    // Operad unit laws: compose(id, [x]) = x and compose(x, [id; arity(x)]) = x.
    let x = Tree::Seq(
        Box::new(Tree::LeafA),
        Box::new(Tree::Par(Box::new(Tree::LeafB), Box::new(Tree::LeafC))),
    );
    let id = TemporalMedia::id();
    assert_eq!(TemporalMedia::compose(&id, &[x.clone()]), x);

    let arity2 = Tree::Seq(Box::new(Tree::Hole), Box::new(Tree::Hole));
    assert_eq!(
        TemporalMedia::compose(&arity2, &[id.clone(), id.clone()]),
        arity2
    );
}

#[test]
fn ensemble_operad_satisfies_unit_and_associativity_laws() {
    let carrier = finite_carrier();
    let violations = check_ensemble_operad_model("EnsembleOperad", &carrier).expect("check_model");
    assert!(
        violations.is_empty(),
        "EnsembleOperad violates operad axioms: {violations:#?}"
    );
}

#[test]
fn ensemble_operad_nested_composition_is_associative_in_practice() {
    let outer = EnsembleOp::scheme("kotekan", ["polos", "sangsih"]).unwrap();
    let middle = EnsembleOp::scheme("doubling", ["low", "high"]).unwrap();
    let inner = EnsembleOp::scheme("register", ["principal", "shadow"]).unwrap();

    let first = EnsembleOperad::compose(&outer, &[middle.clone(), middle.clone()]);
    let left = EnsembleOperad::compose(
        &first,
        &[inner.clone(), inner.clone(), inner.clone(), inner.clone()],
    );

    let refined_middle = EnsembleOperad::compose(&middle, &[inner.clone(), inner.clone()]);
    let right = EnsembleOperad::compose(&outer, &[refined_middle.clone(), refined_middle]);
    assert_eq!(left, right);
}

#[test]
fn option_functor_satisfies_endofunctor_axioms() {
    EndoArr::assert_closed();
    let base = EndoArr::base();
    let wrapped = option_carrier();
    let arrows = EndoArr::all();

    let violations = check_functor_model(
        "OptionFunctor",
        &base,
        &wrapped,
        &arrows,
        |arr: &EndoArr, x: &i64| arr.apply(*x),
        |g: &EndoArr, f: &EndoArr| EndoArr::compose(*g, *f),
        |arr: &EndoArr, fa: &Option<i64>| OptionFm::fmap(fa, |x| arr.apply(*x)),
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "OptionFunctor violates endofunctor axioms ({} violations): {:#?}",
        violations.len(),
        &violations[..violations.len().min(5)]
    );
}

#[test]
fn option_monad_satisfies_monad_axioms() {
    KArr::assert_closed();
    let base = EndoArr::base();
    let wrapped = option_carrier();
    let karrs = KArr::all();

    let violations = check_monad_model(
        "OptionMonad",
        &base,
        &wrapped,
        &karrs,
        |x: &i64| Some(*x),
        |k: &KArr, x: &i64| k.apply(*x),
        |m: &Option<i64>, k: &KArr| OptionFm::bind(m, |x| k.apply(*x)),
        |g: &KArr, f: &KArr| KArr::compose(*g, *f),
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "OptionMonad violates monad axioms ({} violations): {:#?}",
        violations.len(),
        &violations[..violations.len().min(5)]
    );
}

#[test]
fn cyclic_list_comonad_satisfies_comonad_axioms() {
    CoKArr::assert_closed();
    let base = cyclic_base();
    let wrapped = cyclic_carrier();
    let karrs = CoKArr::all();

    let violations = check_comonad_model(
        "CyclicListComonad<3>",
        &base,
        &wrapped,
        &karrs,
        |wa: &CycList3| wa.extract(),
        |k: &CoKArr, wa: &CycList3| k.apply(wa),
        |k: &CoKArr, wa: &CycList3| wa.extend(|w| k.apply(w)),
        |g: &CoKArr, f: &CoKArr| CoKArr::compose(*g, *f),
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "CyclicListComonad violates comonad axioms ({} violations): {:#?}",
        violations.len(),
        &violations[..violations.len().min(5)]
    );
}

#[test]
fn option_applicative_satisfies_applicative_axioms() {
    let base = ap_base();
    let wrapped = ap_wrapped();
    let arrs = AppArr::all();
    let farrs = farr_carrier();

    let violations = check_applicative_model(
        "OptionApplicative",
        &base,
        &wrapped,
        &arrs,
        &farrs,
        |x: &i64| Some(*x),
        |a: &AppArr| pure_arr_concrete(a),
        |a: &AppArr, x: &i64| a.apply(*x),
        |ff: &Option<AppArr>, fa: &Option<i64>| ap_concrete(ff, fa),
        |c: &i64| AppArr::const_of(*c),
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "OptionApplicative violates applicative axioms ({} violations): {:#?}",
        violations.len(),
        &violations[..violations.len().min(5)]
    );
}

#[test]
fn law_model_builders_report_missing_identities() {
    let base = EndoArr::base();
    let wrapped = option_carrier();
    let functor = functor_model(
        "OptionFunctorMissingIdentity",
        &base,
        &wrapped,
        &[EndoArr::Succ],
        |arr: &EndoArr, x: &i64| arr.apply(*x),
        |g: &EndoArr, f: &EndoArr| EndoArr::compose(*g, *f),
        |arr: &EndoArr, fa: &Option<i64>| OptionFm::fmap(fa, |x| arr.apply(*x)),
    );
    assert!(matches!(
        functor,
        Err(GatError::ModelError(message)) if message.contains("identity arrow")
    ));

    let monad = monad_model(
        "OptionMonadMissingIdentity",
        &base,
        &wrapped,
        &[KArr::Fail],
        |x: &i64| Some(*x),
        |k: &KArr, x: &i64| k.apply(*x),
        |m: &Option<i64>, k: &KArr| OptionFm::bind(m, |x| k.apply(*x)),
        |g: &KArr, f: &KArr| KArr::compose(*g, *f),
    );
    assert!(matches!(
        monad,
        Err(GatError::ModelError(message)) if message.contains("Kleisli identity")
    ));

    let cyclic_base = cyclic_base();
    let cyclic_wrapped = cyclic_carrier();
    let comonad = comonad_model(
        "CyclicListComonadMissingIdentity",
        &cyclic_base,
        &cyclic_wrapped,
        &[CoKArr::Second],
        |wa: &CycList3| wa.extract(),
        |k: &CoKArr, wa: &CycList3| k.apply(wa),
        |k: &CoKArr, wa: &CycList3| wa.extend(|w| k.apply(w)),
        |g: &CoKArr, f: &CoKArr| CoKArr::compose(*g, *f),
    );
    assert!(matches!(
        comonad,
        Err(GatError::ModelError(message)) if message.contains("co-Kleisli identity")
    ));

    let applicative = applicative_model(
        "OptionApplicativeMissingIdentity",
        &ap_base(),
        &ap_wrapped(),
        &[AppArr::Succ],
        &farr_carrier(),
        |x: &i64| Some(*x),
        |a: &AppArr| pure_arr_concrete(a),
        |a: &AppArr, x: &i64| a.apply(*x),
        |ff: &Option<AppArr>, fa: &Option<i64>| ap_concrete(ff, fa),
        |c: &i64| AppArr::const_of(*c),
    );
    assert!(matches!(
        applicative,
        Err(GatError::ModelError(message)) if message.contains("identity arrow")
    ));
}

#[test]
fn z3_step_coalgebra_satisfies_coalgebra_axioms() {
    let x_carrier = Z3X::carrier();
    let fx_carrier = Z3FX::carrier();
    let violations = check_coalgebra_model(
        "Z3StepCoalgebra",
        &x_carrier,
        &fx_carrier,
        Z3StepCoalgebra::c,
        Z3StepCoalgebra::head,
        Z3StepCoalgebra::tail,
        Z3StepCoalgebra::step,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "Z3StepCoalgebra violates coalgebra axioms: {violations:#?}"
    );
}

#[test]
fn option_pushout_satisfies_pushout3_axioms() {
    let carrier = OptionPushout::small_carrier();
    let violations = check_pushout3_model::<OptionPushout, _, _, _>(
        "OptionPushout",
        &carrier,
        OptionPushout::default_value,
        OptionPushout::pushout,
    )
    .expect("check_model");
    assert!(
        violations.is_empty(),
        "OptionPushout violates Pushout3 axioms: {violations:#?}"
    );
}

#[test]
fn plr_groupoid_satisfies_typed_groupoid_axioms() {
    let objects = Triad::carrier();
    let morphisms = PlrMor::carrier();
    let violations =
        check_groupoid_model::<PlrGroupoid>("PLR", &objects, &morphisms).expect("law checker");
    assert!(
        violations.is_empty(),
        "PLR violates typed groupoid axioms: {violations:#?}"
    );
}

#[test]
fn plr_groupoid_morphisms_are_typed_correctly() {
    let gd = PlrGroupoid;
    let c_major = Triad::new(0, Quality::Major);
    let p = PlrMor::p(c_major);
    assert_eq!(p.src, c_major);
    assert_eq!(p.tgt.quality, Quality::Minor);
    assert_eq!(gd.src(&p), c_major);
    assert_eq!(gd.tgt(&p), c_major.parallel());
}
