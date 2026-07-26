//! Package-owned tonal progression graphs.
//!
//! These graphs preserve the useful named progression data that predates the
//! package architecture without presenting Western chord symbols, functional
//! labels, or PLR operations as universal music types. Nodes carry typed
//! [`TonalChord`] structure. Edges carry either a package-owned functional
//! interpretation or an executable [`TonalMorphism`]. Exact stochastic choice
//! is delegated to [`neume_stoch::Mass`], and realization remains a separate
//! concern.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use neume_stoch::{Mass, MassError, SeedLabel, SeedPath};

use crate::{
    ChordSymbol, EnharmonicPreference, HarmonicFunction, PlrGenerator, TonalChord, TonalMorphism,
    TonalSonority, TonalTransformError, apply_tonal_transform,
};

/// One typed state in a tonal progression graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalProgressionNode {
    id: String,
    chord: TonalChord,
    function: HarmonicFunction,
}

impl TonalProgressionNode {
    /// Construct a package-owned progression state.
    #[must_use]
    pub fn new(id: impl Into<String>, chord: TonalChord, function: HarmonicFunction) -> Self {
        Self {
            id: id.into(),
            chord,
            function,
        }
    }

    /// Stable state identifier within the recipe.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Spelling-aware chord structure.
    #[must_use]
    pub const fn chord(&self) -> &TonalChord {
        &self.chord
    }

    /// Explicit package-local functional interpretation.
    #[must_use]
    pub const fn function(&self) -> HarmonicFunction {
        self.function
    }
}

/// Typed relation carried by one progression edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TonalProgressionRelation {
    /// A change in explicit functional interpretation.
    Functional {
        /// Function at the source node.
        from: HarmonicFunction,
        /// Function at the target node.
        to: HarmonicFunction,
    },
    /// An executable package transform whose result must equal the target
    /// node's chord.
    Transform(TonalMorphism),
}

/// One exact-weight edge in a tonal progression graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalProgressionEdge {
    from: usize,
    to: usize,
    relation: TonalProgressionRelation,
    weight: u64,
}

impl TonalProgressionEdge {
    /// Construct an edge.
    #[must_use]
    pub const fn new(
        from: usize,
        to: usize,
        relation: TonalProgressionRelation,
        weight: u64,
    ) -> Self {
        Self {
            from,
            to,
            relation,
            weight,
        }
    }

    /// Source node index.
    #[must_use]
    pub const fn from(&self) -> usize {
        self.from
    }

    /// Target node index.
    #[must_use]
    pub const fn to(&self) -> usize {
        self.to
    }

    /// Typed edge relation.
    #[must_use]
    pub const fn relation(&self) -> &TonalProgressionRelation {
        &self.relation
    }

    /// Exact nonnegative branch weight.
    #[must_use]
    pub const fn weight(&self) -> u64 {
        self.weight
    }
}

/// A finite package-owned progression graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalProgressionRecipe {
    name: String,
    scope: String,
    nodes: Vec<TonalProgressionNode>,
    edges: Vec<TonalProgressionEdge>,
    initial: usize,
}

impl TonalProgressionRecipe {
    /// Validate a progression graph.
    ///
    /// Transform edges are evaluated during construction. This makes the
    /// declared target structural data agree with the executable typed
    /// morphism before a recipe enters the registry.
    pub fn new(
        name: impl Into<String>,
        scope: impl Into<String>,
        nodes: impl Into<Vec<TonalProgressionNode>>,
        edges: impl Into<Vec<TonalProgressionEdge>>,
        initial: usize,
    ) -> Result<Self, TonalProgressionError> {
        let name = name.into();
        let scope = scope.into();
        let nodes = nodes.into();
        let edges = edges.into();
        if nodes.get(initial).is_none() {
            return Err(TonalProgressionError::InvalidInitial {
                initial,
                nodes: nodes.len(),
            });
        }
        let mut ids = BTreeSet::new();
        for node in &nodes {
            if node.id.is_empty() || !ids.insert(node.id.clone()) {
                return Err(TonalProgressionError::DuplicateNode(node.id.clone()));
            }
        }
        for (index, edge) in edges.iter().enumerate() {
            let source =
                nodes
                    .get(edge.from)
                    .ok_or(TonalProgressionError::InvalidEdgeEndpoint {
                        edge: index,
                        endpoint: edge.from,
                    })?;
            let target = nodes
                .get(edge.to)
                .ok_or(TonalProgressionError::InvalidEdgeEndpoint {
                    edge: index,
                    endpoint: edge.to,
                })?;
            if edge.weight == 0 {
                return Err(TonalProgressionError::ZeroWeight { edge: index });
            }
            match &edge.relation {
                TonalProgressionRelation::Functional { from, to } => {
                    if source.function != *from || target.function != *to {
                        return Err(TonalProgressionError::FunctionalEndpoint { edge: index });
                    }
                }
                TonalProgressionRelation::Transform(morphism) => {
                    let transformed = apply_tonal_transform(source.chord(), morphism.clone())?;
                    if transformed.target != *target.chord() {
                        return Err(TonalProgressionError::TransformTarget {
                            edge: index,
                            expected: ChordSymbol::from(target.chord().clone()).emit(),
                            actual: ChordSymbol::from(transformed.target).emit(),
                        });
                    }
                }
            }
        }
        Ok(Self {
            name,
            scope,
            nodes,
            edges,
            initial,
        })
    }

    /// Stable recipe name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Tradition/repertoire scope claimed by this package data.
    #[must_use]
    pub fn scope(&self) -> &str {
        &self.scope
    }

    /// Typed graph nodes.
    #[must_use]
    pub fn nodes(&self) -> &[TonalProgressionNode] {
        &self.nodes
    }

    /// Typed exact-weight edges.
    #[must_use]
    pub fn edges(&self) -> &[TonalProgressionEdge] {
        &self.edges
    }

    /// Initial node index.
    #[must_use]
    pub const fn initial(&self) -> usize {
        self.initial
    }

    /// Generate an abstract progression path without choosing voicings,
    /// registers, timing, or output events.
    pub fn walk(
        &self,
        length: u32,
        seed_path: &SeedPath,
    ) -> Result<TonalProgressionWalk, TonalProgressionError> {
        if length == 0 {
            return Ok(TonalProgressionWalk {
                chords: Vec::new(),
                relations: Vec::new(),
            });
        }
        let mut node = self.initial;
        let mut chords = vec![self.nodes[node].chord.clone()];
        let mut relations = Vec::with_capacity(length.saturating_sub(1) as usize);
        for step in 1..length {
            let choices = self
                .edges
                .iter()
                .enumerate()
                .filter(|(_, edge)| edge.from == node)
                .map(|(index, edge)| (edge.weight, index))
                .collect::<Vec<_>>();
            if choices.is_empty() {
                return Err(TonalProgressionError::DeadEnd {
                    recipe: self.name.clone(),
                    node,
                });
            }
            let branch = Mass::weighted(choices)?.sample(
                &seed_path
                    .child(SeedLabel::Name(self.name.clone()))
                    .child(SeedLabel::Index(u64::from(step))),
            );
            let edge = &self.edges[branch];
            relations.push(edge.relation.clone());
            node = edge.to;
            chords.push(self.nodes[node].chord.clone());
        }
        Ok(TonalProgressionWalk { chords, relations })
    }
}

/// One generated abstract progression path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonalProgressionWalk {
    chords: Vec<TonalChord>,
    relations: Vec<TonalProgressionRelation>,
}

impl TonalProgressionWalk {
    /// Chords in path order.
    #[must_use]
    pub fn chords(&self) -> &[TonalChord] {
        &self.chords
    }

    /// Relation between each adjacent chord pair.
    #[must_use]
    pub fn relations(&self) -> &[TonalProgressionRelation] {
        &self.relations
    }
}

/// Progression graph construction or generation failure.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TonalProgressionError {
    /// Initial node is outside the graph.
    #[error("initial node {initial} is outside a graph with {nodes} nodes")]
    InvalidInitial {
        /// Requested initial index.
        initial: usize,
        /// Node count.
        nodes: usize,
    },
    /// Node identifiers must be nonempty and unique.
    #[error("duplicate or empty progression node id `{0}`")]
    DuplicateNode(String),
    /// Edge endpoint is outside the graph.
    #[error("edge {edge} references missing node {endpoint}")]
    InvalidEdgeEndpoint {
        /// Edge index.
        edge: usize,
        /// Invalid endpoint.
        endpoint: usize,
    },
    /// Exact branch weights must be positive.
    #[error("edge {edge} has zero branch weight")]
    ZeroWeight {
        /// Edge index.
        edge: usize,
    },
    /// Functional relation endpoints disagree with their node analyses.
    #[error("functional relation on edge {edge} disagrees with node functions")]
    FunctionalEndpoint {
        /// Edge index.
        edge: usize,
    },
    /// Executing a typed transform did not produce its declared target.
    #[error("transform edge {edge} declares target {expected}, but evaluates to {actual}")]
    TransformTarget {
        /// Edge index.
        edge: usize,
        /// Declared target chord.
        expected: String,
        /// Evaluated target chord.
        actual: String,
    },
    /// A generated path reached a node with no outgoing relation.
    #[error("progression `{recipe}` reached dead-end node {node}")]
    DeadEnd {
        /// Recipe name.
        recipe: String,
        /// Dead-end node.
        node: usize,
    },
    /// Chord notation failed while building bundled data.
    #[error(transparent)]
    Notation(#[from] crate::NotationError),
    /// A typed tonal transform was inapplicable.
    #[error(transparent)]
    Transform(#[from] TonalTransformError),
    /// Exact finite branch mass was malformed.
    #[error(transparent)]
    Mass(#[from] MassError),
}

/// Named package-owned tonal progression graphs.
pub static TONAL_PROGRESSION_RECIPES: LazyLock<BTreeMap<&'static str, TonalProgressionRecipe>> =
    LazyLock::new(|| {
        [
            ("functional_tsd", functional_tsd()),
            ("ii_v_i", ii_v_i()),
            ("twelve_bar_blues", twelve_bar_blues()),
            ("montuno", montuno()),
            ("plr_cycle", plr_cycle()),
        ]
        .into_iter()
        .map(|(name, recipe)| {
            (
                name,
                recipe.expect("bundled tonal progression data is valid"),
            )
        })
        .collect()
    });

/// Look up a named package-owned tonal progression graph.
#[must_use]
pub fn tonal_progression_recipe(name: &str) -> Option<&'static TonalProgressionRecipe> {
    TONAL_PROGRESSION_RECIPES.get(name)
}

fn chord(symbol: &str) -> Result<TonalChord, TonalProgressionError> {
    match ChordSymbol::parse(symbol)?.into_sonority() {
        TonalSonority::Chord(chord) => Ok(chord),
        TonalSonority::Polychord(_) => unreachable!("bundled symbols contain no polychords"),
    }
}

fn node(
    id: impl Into<String>,
    symbol: &str,
    function: HarmonicFunction,
) -> Result<TonalProgressionNode, TonalProgressionError> {
    Ok(TonalProgressionNode::new(id, chord(symbol)?, function))
}

const fn functional(from: HarmonicFunction, to: HarmonicFunction) -> TonalProgressionRelation {
    TonalProgressionRelation::Functional { from, to }
}

fn functional_tsd() -> Result<TonalProgressionRecipe, TonalProgressionError> {
    use HarmonicFunction::{Chromatic, Dominant, Predominant, Tonic};
    TonalProgressionRecipe::new(
        "functional_tsd",
        "Western functional-tonal prototype in C major",
        vec![
            node("tonic", "Cmaj7", Tonic)?,
            node("predominant", "Fmaj7", Predominant)?,
            node("dominant", "G7", Dominant)?,
            node("tritone_substitute", "Db7", Chromatic)?,
        ],
        vec![
            TonalProgressionEdge::new(0, 1, functional(Tonic, Predominant), 1),
            TonalProgressionEdge::new(0, 2, functional(Tonic, Dominant), 1),
            TonalProgressionEdge::new(1, 2, functional(Predominant, Dominant), 2),
            TonalProgressionEdge::new(2, 0, functional(Dominant, Tonic), 6),
            TonalProgressionEdge::new(
                2,
                3,
                TonalProgressionRelation::Transform(TonalMorphism::TritoneSubstitution {
                    spelling: EnharmonicPreference::Flats,
                }),
                1,
            ),
            TonalProgressionEdge::new(3, 0, functional(Chromatic, Tonic), 1),
        ],
        0,
    )
}

fn ii_v_i() -> Result<TonalProgressionRecipe, TonalProgressionError> {
    use HarmonicFunction::{Chromatic, Dominant, Predominant, Tonic};
    TonalProgressionRecipe::new(
        "ii_v_i",
        "Jazz-oriented ii–V–I prototype in C major",
        vec![
            node("ii", "Dm7", Predominant)?,
            node("V", "G7", Dominant)?,
            node("I", "Cmaj7", Tonic)?,
            node("subV", "Db7", Chromatic)?,
        ],
        vec![
            TonalProgressionEdge::new(0, 1, functional(Predominant, Dominant), 1),
            TonalProgressionEdge::new(1, 2, functional(Dominant, Tonic), 3),
            TonalProgressionEdge::new(
                1,
                3,
                TonalProgressionRelation::Transform(TonalMorphism::TritoneSubstitution {
                    spelling: EnharmonicPreference::Flats,
                }),
                1,
            ),
            TonalProgressionEdge::new(3, 2, functional(Chromatic, Tonic), 1),
            TonalProgressionEdge::new(2, 0, functional(Tonic, Predominant), 1),
        ],
        0,
    )
}

fn twelve_bar_blues() -> Result<TonalProgressionRecipe, TonalProgressionError> {
    use HarmonicFunction::{Dominant, Predominant, Tonic};
    let symbols = [
        ("bar_1", "C7", Tonic),
        ("bar_2", "C7", Tonic),
        ("bar_3", "C7", Tonic),
        ("bar_4", "C7", Tonic),
        ("bar_5", "F7", Predominant),
        ("bar_6", "F7", Predominant),
        ("bar_7", "C7", Tonic),
        ("bar_8", "C7", Tonic),
        ("bar_9", "G7", Dominant),
        ("bar_10", "F7", Predominant),
        ("bar_11", "C7", Tonic),
        ("bar_12", "G7", Dominant),
    ];
    let nodes = symbols
        .into_iter()
        .map(|(id, symbol, function)| node(id, symbol, function))
        .collect::<Result<Vec<_>, _>>()?;
    let edges = (0..nodes.len())
        .map(|from| {
            let to = (from + 1) % nodes.len();
            TonalProgressionEdge::new(
                from,
                to,
                functional(nodes[from].function, nodes[to].function),
                1,
            )
        })
        .collect::<Vec<_>>();
    TonalProgressionRecipe::new(
        "twelve_bar_blues",
        "Common twelve-bar blues harmonic form in C",
        nodes,
        edges,
        0,
    )
}

fn montuno() -> Result<TonalProgressionRecipe, TonalProgressionError> {
    use HarmonicFunction::{Predominant, Tonic};
    TonalProgressionRecipe::new(
        "montuno",
        "Simplified minor i–iv Afro-Cuban popular-music prototype in C",
        vec![node("i", "Cm7", Tonic)?, node("iv", "Fm7", Predominant)?],
        vec![
            TonalProgressionEdge::new(0, 1, functional(Tonic, Predominant), 1),
            TonalProgressionEdge::new(1, 0, functional(Predominant, Tonic), 1),
        ],
        0,
    )
}

fn plr_cycle() -> Result<TonalProgressionRecipe, TonalProgressionError> {
    let mut nodes = vec![TonalProgressionNode::new(
        "plr_0",
        chord("C")?,
        HarmonicFunction::Chromatic,
    )];
    let mut edges = Vec::new();
    let mut current = 0;
    for step in 0..24 {
        let generator = if step % 2 == 0 {
            PlrGenerator::Parallel
        } else {
            PlrGenerator::Relative
        };
        let morphism = TonalMorphism::Plr {
            generator,
            spelling: EnharmonicPreference::Flats,
        };
        let target = apply_tonal_transform(nodes[current].chord(), morphism.clone())?.target;
        let to = nodes
            .iter()
            .position(|node| node.chord == target)
            .unwrap_or_else(|| {
                let index = nodes.len();
                nodes.push(TonalProgressionNode::new(
                    format!("plr_{index}"),
                    target,
                    HarmonicFunction::Chromatic,
                ));
                index
            });
        edges.push(TonalProgressionEdge::new(
            current,
            to,
            TonalProgressionRelation::Transform(morphism),
            1,
        ));
        if to == 0 {
            return TonalProgressionRecipe::new(
                "plr_cycle",
                "Neo-Riemannian alternating P/R orbit from C major",
                nodes,
                edges,
                0,
            );
        }
        current = to;
    }
    unreachable!("the finite PLR P/R orbit returns to its initial triad")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_registry_preserves_all_migrated_progressions() {
        assert_eq!(
            TONAL_PROGRESSION_RECIPES
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            [
                "functional_tsd",
                "ii_v_i",
                "montuno",
                "plr_cycle",
                "twelve_bar_blues",
            ]
        );
    }

    #[test]
    fn seeded_walk_is_reproducible_and_keeps_typed_relations() {
        let recipe = tonal_progression_recipe("ii_v_i").unwrap();
        let path = SeedPath::root(42);
        let first = recipe.walk(16, &path).unwrap();
        let second = recipe.walk(16, &path).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.chords().len(), 16);
        assert_eq!(first.relations().len(), 15);
    }

    #[test]
    fn every_registered_transform_edge_is_executable() {
        for recipe in TONAL_PROGRESSION_RECIPES.values() {
            for edge in recipe.edges() {
                if let TonalProgressionRelation::Transform(morphism) = edge.relation() {
                    let result = apply_tonal_transform(
                        recipe.nodes()[edge.from()].chord(),
                        morphism.clone(),
                    )
                    .unwrap();
                    assert_eq!(result.target, *recipe.nodes()[edge.to()].chord());
                }
            }
        }
    }
}
