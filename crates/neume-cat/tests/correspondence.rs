//! Pure-Rust semantic and bounded law checks for finite correspondences.

use neume_cat::Category;
use neume_cat::correspondence::{
    Branch, CorrespondenceAlgebra, CorrespondenceAlgebraLaw, CorrespondenceError,
    DecorationSequence, EntitySet, FiniteCategoryLaw, FiniteCorrespondenceCategory,
    WeightedCorrespondenceAlgebra, Witness, WitnessAlgebra, WitnessSet,
    check_correspondence_algebra_laws, check_finite_category_laws,
};
use neume_cat::instances::weighted_path::{
    CostVector, LexicographicPolicy, PathAlgebra, PathWeight, TieBreakKey,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Entity(&'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Mark {
    Hold,
    Divide,
    Resolve,
}

type Decoration = DecorationSequence<Mark>;
type Cost = CostVector<2>;
type Algebra = WitnessAlgebra<Decoration, Cost>;
type Correspondences = FiniteCorrespondenceCategory<Entity, Algebra>;
type Label = WitnessSet<Decoration, Cost>;

fn entities(names: &[&'static str]) -> EntitySet<Entity> {
    EntitySet::new(names.iter().copied().map(Entity)).expect("unique test entities")
}

fn label(mark: Mark, cost: [u64; 2]) -> Label {
    WitnessSet::singleton(Witness::new(
        DecorationSequence::new(vec![mark]),
        CostVector::new(cost),
    ))
}

#[test]
fn witness_label_algebra_passes_every_bounded_semiring_law() {
    let algebra = Algebra::new();
    let samples = [
        algebra.zero(),
        algebra.one(),
        label(Mark::Hold, [0, 0]),
        label(Mark::Divide, [1, 2]),
        label(Mark::Resolve, [3, 1]),
    ];
    let violations = check_correspondence_algebra_laws(&algebra, &samples);
    assert!(violations.is_empty(), "{violations:#?}");
}

#[derive(Clone)]
struct ExclusiveAlternative;

impl CorrespondenceAlgebra for ExclusiveAlternative {
    type Label = bool;

    fn zero(&self) -> Self::Label {
        false
    }

    fn one(&self) -> Self::Label {
        true
    }

    fn sequential(&self, earlier: &Self::Label, later: &Self::Label) -> Self::Label {
        *earlier && *later
    }

    fn alternative(&self, left: &Self::Label, right: &Self::Label) -> Self::Label {
        *left ^ *right
    }
}

#[test]
fn algebra_checker_retains_an_exact_idempotence_counterexample() {
    let violations = check_correspondence_algebra_laws(&ExclusiveAlternative, &[false, true]);
    let witness = violations
        .iter()
        .find(|violation| violation.law == CorrespondenceAlgebraLaw::AlternativeIdempotence)
        .expect("exclusive alternative is not idempotent");
    assert_eq!(witness.assignment, [1]);
    assert_eq!(
        CorrespondenceAlgebraLaw::AlternativeIdempotence.name(),
        "correspondence_alternative_idempotence"
    );
}

#[test]
fn algebra_checker_rejects_vacuous_evidence() {
    let violations = check_correspondence_algebra_laws(&ExclusiveAlternative, &[]);
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].law, CorrespondenceAlgebraLaw::NonEmptyCarrier);
}

#[test]
fn fixed_satb_is_the_same_four_continuation_relation() {
    let category = Correspondences::new(Algebra::new());
    let source = entities(&["S0", "A0", "T0", "B0"]);
    let target = entities(&["S1", "A1", "T1", "B1"]);
    let correspondence = category
        .correspondence(
            source,
            target,
            [
                Branch::new(Entity("S0"), Entity("S1"), label(Mark::Hold, [0, 0])),
                Branch::new(Entity("A0"), Entity("A1"), label(Mark::Hold, [0, 0])),
                Branch::new(Entity("T0"), Entity("T1"), label(Mark::Hold, [0, 0])),
                Branch::new(Entity("B0"), Entity("B1"), label(Mark::Hold, [0, 0])),
            ],
        )
        .expect("SATB endpoints are declared");

    let shape = correspondence.shape();
    assert_eq!(shape.continuations.len(), 4);
    assert!(shape.splits.is_empty());
    assert!(shape.merges.is_empty());
    assert!(shape.entries.is_empty());
    assert!(shape.exits.is_empty());
}

#[test]
fn divisi_strings_are_a_relation_split_without_a_special_voice_type() {
    let category = Correspondences::new(Algebra::new());
    let correspondence = category
        .correspondence(
            entities(&["violin", "cello"]),
            entities(&["violin-1", "violin-2", "cello-next"]),
            [
                Branch::new(
                    Entity("violin"),
                    Entity("violin-1"),
                    label(Mark::Divide, [1, 0]),
                ),
                Branch::new(
                    Entity("violin"),
                    Entity("violin-2"),
                    label(Mark::Divide, [1, 1]),
                ),
                Branch::new(
                    Entity("cello"),
                    Entity("cello-next"),
                    label(Mark::Hold, [0, 0]),
                ),
            ],
        )
        .expect("divisi endpoints are declared");

    let shape = correspondence.shape();
    assert_eq!(
        shape.splits,
        vec![(
            Entity("violin"),
            vec![Entity("violin-1"), Entity("violin-2")]
        )]
    );
    assert_eq!(
        shape.continuations,
        vec![(Entity("cello"), Entity("cello-next"))]
    );
}

#[test]
fn chord_cardinality_change_and_disappearing_voice_use_entries_merges_and_exits() {
    let category = Correspondences::new(Algebra::new());
    let expansion = category
        .correspondence(
            entities(&["C", "E", "G"]),
            entities(&["C-next", "E-next", "G-next", "B-entry"]),
            [
                Branch::new(Entity("C"), Entity("C-next"), label(Mark::Hold, [0, 0])),
                Branch::new(Entity("E"), Entity("E-next"), label(Mark::Hold, [0, 0])),
                Branch::new(Entity("G"), Entity("G-next"), label(Mark::Hold, [0, 0])),
            ],
        )
        .expect("cardinality expansion is a finite relation");
    assert_eq!(expansion.shape().entries, vec![Entity("B-entry")]);

    let contraction = category
        .correspondence(
            entities(&["C-next", "E-next", "G-next", "B-entry"]),
            entities(&["C-final", "G-final"]),
            [
                Branch::new(
                    Entity("C-next"),
                    Entity("C-final"),
                    label(Mark::Hold, [0, 0]),
                ),
                Branch::new(
                    Entity("E-next"),
                    Entity("G-final"),
                    label(Mark::Resolve, [1, 0]),
                ),
                Branch::new(
                    Entity("G-next"),
                    Entity("G-final"),
                    label(Mark::Hold, [0, 0]),
                ),
            ],
        )
        .expect("cardinality contraction is a finite relation");
    let shape = contraction.shape();
    assert_eq!(
        shape.merges,
        vec![(Entity("G-final"), vec![Entity("E-next"), Entity("G-next")])]
    );
    assert_eq!(shape.exits, vec![Entity("B-entry")]);
}

#[test]
fn composition_combines_typed_decorations_and_exact_costs_associatively() {
    let category = Correspondences::new(Algebra::new());
    let first = category
        .correspondence(
            entities(&["a"]),
            entities(&["b"]),
            [Branch::new(
                Entity("a"),
                Entity("b"),
                label(Mark::Divide, [1, 2]),
            )],
        )
        .unwrap();
    let second = category
        .correspondence(
            entities(&["b"]),
            entities(&["c"]),
            [Branch::new(
                Entity("b"),
                Entity("c"),
                label(Mark::Resolve, [3, 4]),
            )],
        )
        .unwrap();
    let third = category
        .correspondence(
            entities(&["c"]),
            entities(&["d"]),
            [Branch::new(
                Entity("c"),
                Entity("d"),
                label(Mark::Hold, [5, 6]),
            )],
        )
        .unwrap();

    assert_eq!(
        category.compose(&category.id(first.source()), &first),
        Some(first.clone())
    );
    assert_eq!(
        category.compose(&first, &category.id(first.target())),
        Some(first.clone())
    );
    let left = category
        .compose(&category.compose(&first, &second).unwrap(), &third)
        .unwrap();
    let right = category
        .compose(&first, &category.compose(&second, &third).unwrap())
        .unwrap();
    assert_eq!(left, right);

    let witness = left
        .label(&Entity("a"), &Entity("d"))
        .unwrap()
        .iter()
        .next()
        .unwrap();
    assert_eq!(
        witness.decoration.items(),
        &[Mark::Divide, Mark::Resolve, Mark::Hold]
    );
    assert_eq!(witness.cost, CostVector::new([9, 12]));
}

#[test]
fn deterministic_maps_make_identity_and_branch_order_stable() {
    let category = Correspondences::new(Algebra::new());
    let object = entities(&["z", "a", "m"]);
    let identity = category.id(&object);
    let endpoints = identity
        .branches()
        .map(|(source, target, _)| (*source, *target))
        .collect::<Vec<_>>();
    assert_eq!(
        endpoints,
        vec![
            (Entity("a"), Entity("a")),
            (Entity("m"), Entity("m")),
            (Entity("z"), Entity("z"))
        ]
    );
    assert_eq!(category.id(&object), identity);
}

#[test]
fn malformed_endpoints_duplicate_entities_and_duplicate_branches_are_rejected() {
    assert!(EntitySet::new([Entity("a"), Entity("a")]).is_err());

    let category = Correspondences::new(Algebra::new());
    let unknown = category.correspondence(
        entities(&["a"]),
        entities(&["b"]),
        [Branch::new(
            Entity("missing"),
            Entity("b"),
            label(Mark::Hold, [0, 0]),
        )],
    );
    assert!(matches!(
        unknown,
        Err(CorrespondenceError::UnknownSource(Entity("missing")))
    ));

    let unknown_target = category.correspondence(
        entities(&["a"]),
        entities(&["b"]),
        [Branch::new(
            Entity("a"),
            Entity("missing"),
            label(Mark::Hold, [0, 0]),
        )],
    );
    assert!(matches!(
        unknown_target,
        Err(CorrespondenceError::UnknownTarget(Entity("missing")))
    ));

    let duplicate = category.correspondence(
        entities(&["a"]),
        entities(&["b"]),
        [
            Branch::new(Entity("a"), Entity("b"), label(Mark::Hold, [0, 0])),
            Branch::new(Entity("a"), Entity("b"), label(Mark::Resolve, [1, 0])),
        ],
    );
    assert!(matches!(
        duplicate,
        Err(CorrespondenceError::DuplicateBranch {
            source: Entity("a"),
            target: Entity("b")
        })
    ));
}

#[test]
fn weighted_adapter_selects_the_best_parallel_middle_path() {
    let paths = PathAlgebra::new(LexicographicPolicy::<1>::standard());
    let category =
        FiniteCorrespondenceCategory::<Entity, _>::new(WeightedCorrespondenceAlgebra::new(paths));
    let first = category
        .correspondence(
            entities(&["source"]),
            entities(&["middle-a", "middle-b"]),
            [
                Branch::new(
                    Entity("source"),
                    Entity("middle-a"),
                    PathWeight::reachable(CostVector::new([5]), TieBreakKey::new(0)),
                ),
                Branch::new(
                    Entity("source"),
                    Entity("middle-b"),
                    PathWeight::reachable(CostVector::new([2]), TieBreakKey::new(1)),
                ),
            ],
        )
        .unwrap();
    let second = category
        .correspondence(
            entities(&["middle-a", "middle-b"]),
            entities(&["target"]),
            [
                Branch::new(
                    Entity("middle-a"),
                    Entity("target"),
                    PathWeight::reachable(CostVector::new([1]), TieBreakKey::new(0)),
                ),
                Branch::new(
                    Entity("middle-b"),
                    Entity("target"),
                    PathWeight::reachable(CostVector::new([1]), TieBreakKey::new(0)),
                ),
            ],
        )
        .unwrap();

    let composed = category.compose(&first, &second).unwrap();
    assert_eq!(
        composed.label(&Entity("source"), &Entity("target")),
        Some(&PathWeight::reachable(
            CostVector::new([3]),
            TieBreakKey::new(1)
        ))
    );
}

#[test]
fn complete_singleton_relation_carrier_passes_bounded_law_checker() {
    type TinyCategory = FiniteCorrespondenceCategory<u8, WitnessAlgebra<(), CostVector<1>>>;
    let category = TinyCategory::new(WitnessAlgebra::new());
    let object = EntitySet::new([0]).unwrap();
    let empty = category
        .correspondence(object.clone(), object.clone(), [])
        .unwrap();
    let identity = category.id(&object);
    let violations = check_finite_category_laws(&category, &[object], &[empty, identity]);
    assert!(violations.is_empty(), "{violations:#?}");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BrokenArrow {
    Identity,
    A,
    B,
}

#[derive(Debug)]
struct BrokenCategory;

impl Category for BrokenCategory {
    type Obj = ();
    type Mor = BrokenArrow;

    fn src(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn tgt(&self, _morphism: &Self::Mor) -> Self::Obj {}

    fn id(&self, _object: &Self::Obj) -> Self::Mor {
        BrokenArrow::Identity
    }

    fn compose(&self, first: &Self::Mor, second: &Self::Mor) -> Option<Self::Mor> {
        Some(match (*first, *second) {
            (BrokenArrow::Identity, value) | (value, BrokenArrow::Identity) => value,
            (BrokenArrow::A, _) => BrokenArrow::B,
            (BrokenArrow::B, _) => BrokenArrow::A,
        })
    }
}

#[test]
fn deliberately_broken_model_reports_named_associativity_violation() {
    let violations = check_finite_category_laws(
        &BrokenCategory,
        &[()],
        &[BrokenArrow::Identity, BrokenArrow::A, BrokenArrow::B],
    );
    assert!(
        violations.iter().any(
            |violation| violation.law == FiniteCategoryLaw::Associativity
                && violation.law.name() == "associativity"
        ),
        "{violations:#?}"
    );
}
