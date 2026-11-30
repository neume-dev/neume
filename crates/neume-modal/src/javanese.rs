//! Corpus-bounded Central Javanese pathet teaching context.
//!
//! This module does not define a universal slendro tuning or a complete theory
//! of pathet. It makes one small teaching corpus executable, requires callers
//! to name that corpus and its software tuning coordinate, and refuses claims
//! that the corpus does not support.

use crate::{
    Cadence, CharacteristicGesture, DirectionalFramework, FrameworkError, MelodicDirection,
    MelodicPole, MelodicPosition, MelodicRoute, MovementKind, PoleFunction, RegisterBand,
    RouteDiagnostic, RouteMovement,
};

/// Stable identity of the software tuning table used by this teaching model.
pub const JAVANESE_TEACHING_TUNING_ID: &str = "neume_teaching_slendro_5";
/// Pathet identity admitted by this teaching model.
pub const JAVANESE_TEACHING_PATHET_ID: &str = "central_javanese.slendro.sanga";
/// Exact corpus identity admitted by this teaching model.
pub const JAVANESE_TEACHING_CORPUS_ID: &str =
    "sukamso_drummond_gender_lessons.sanga_recognition.v1";
/// Exact route identity included in the declared corpus.
pub const JAVANESE_TEACHING_ROUTE_ID: &str = "sanga.teaching.descent.to.5";

/// One citable source carried by the executable context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PathetSource {
    /// Stable source key.
    pub key: &'static str,
    /// Bibliographic citation.
    pub citation: &'static str,
    /// URL or archival locator.
    pub locator: &'static str,
    /// Exact role of the source in this model.
    pub supports: &'static str,
}

/// Research sources for the bounded teaching context.
pub const JAVANESE_PATHET_SOURCES: &[PathetSource] = &[
    PathetSource {
        key: "drummond_sukamso_2005",
        citation: "Barry Drummond, Beginning Central Javanese Gender, based on lessons with Sukamso, 2005 edition.",
        locator: "https://www.gamelan.org/library/sukamso_gender.pdf",
        supports: "A deliberately simple recognition mnemonic for slendro sanga, seleh terminology, and relative register descriptions for slenthem, gender barung, and gender panerus.",
    },
    PathetSource {
        key: "hastanto_1985",
        citation: "Sri Hastanto, The Concept of Pathet in Central Javanese Gamelan Music, doctoral thesis, Durham University, 1985.",
        locator: "http://etheses.dur.ac.uk/10680/",
        supports: "Historical and analytical context showing that pathet requires substantially more than pitch-set membership.",
    },
    PathetSource {
        key: "ishida_2008",
        citation: "Noriko Ishida, The Textures of Central Javanese Gamelan Music: Pre-notation and Its Discontents, Bijdragen tot de Taal-, Land- en Volkenkunde 164(4), 2008.",
        locator: "https://www.jstor.org/stable/27868560",
        supports: "The need to relate pathet claims to an actual pitch reference and the historical plurality of pathet theories.",
    },
    PathetSource {
        key: "sumarsam_theorizing",
        citation: "Sumarsam, Theorizing About Music, Wesleyan University course notes, revised 2023.",
        locator: "https://sumarsam.faculty.wesleyan.edu/files/2023/01/2_Theorizing_About_Music.pdf",
        supports: "Broader Central Javanese theoretical context and a warning against reducing practice to one decontextualized rule system.",
    },
];

/// One explicit boundary on claims made by this context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PathetModelingLimit {
    /// Stable limit key.
    pub key: &'static str,
    /// What this context does not represent or guarantee.
    pub description: &'static str,
}

/// Modeling limits carried by the executable context.
pub const JAVANESE_PATHET_LIMITS: &[PathetModelingLimit] = &[
    PathetModelingLimit {
        key: "no_standard_tuning",
        description: "The cents table is a Neume teaching coordinate. It is not a measurement of Sukamso's instruments, the Mills College ensemble, or a standard slendro tuning.",
    },
    PathetModelingLimit {
        key: "recognition_not_grammar",
        description: "The descending 2 1 6 5 mnemonic and noted tone tendencies are elementary recognition aids from the declared source, not necessary or sufficient universal rules for slendro sanga.",
    },
    PathetModelingLimit {
        key: "no_complete_garap",
        description: "The model does not infer cengkok, instrument-specific garap, irama, damping, ensemble interaction, or the contextual interpretation of seleh.",
    },
    PathetModelingLimit {
        key: "relative_register_only",
        description: "Register functions preserve only relative low, central, and high regions documented in the teaching source. They do not prescribe orchestration or instrument ranges.",
    },
    PathetModelingLimit {
        key: "finite_teaching_corpus",
        description: "Only the named teaching route and enumerated claims belong to this corpus. The context rejects extrapolation to other pathet, ensembles, repertoires, or performance claims.",
    },
];

/// Exact tuning coordinate required by the context.
#[derive(Clone, Debug, PartialEq)]
pub struct TeachingTuningIdentity {
    /// Registry key selected by Neume source.
    pub registry_key: &'static str,
    /// Kepatihan labels used only as coordinates in this context.
    pub degree_labels: [&'static str; 5],
    /// Exact repeating cents table used by the software teaching coordinate.
    pub cents: [f64; 5],
    /// Scope statement that must travel with the identity.
    pub scope: &'static str,
}

/// Pathet facts admitted by the bounded source corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeachingPathetProfile {
    /// Exact scoped pathet identity.
    pub identity: &'static str,
    /// Source-described recognition mnemonic.
    pub recognition_mnemonic: [&'static str; 4],
    /// Source-described important seleh labels.
    pub documented_seleh: [&'static str; 2],
    /// Tone described as avoided by the elementary recognition note.
    ///
    /// This remains evidence metadata and is not removed from the carrier.
    pub recognition_caution: &'static str,
}

/// Relative registral function retained from the teaching source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TeachingRegisterFunction {
    /// Stable function key.
    pub key: &'static str,
    /// Register band in the directional framework.
    pub band: &'static str,
    /// Source terminology that motivated the relative region.
    pub source_role: &'static str,
    /// Bounded interpretation.
    pub description: &'static str,
}

/// A claim that this teaching context can attempt to certify.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PathetClaim {
    /// The source records the elementary cadence mnemonic under this name.
    RecognitionCadence {
        /// Required corpus-local gesture name.
        gesture: String,
    },
    /// The source describes a tone label as an important seleh.
    DocumentedSeleh {
        /// Kepatihan tone label.
        tone: String,
    },
    /// The source supports one relative register function.
    RegisterFunction {
        /// Stable register-function key.
        function: String,
    },
    /// A named route is included in and valid for the teaching corpus.
    DirectionalRoute {
        /// Exact corpus-local route name.
        route: String,
    },
}

/// Fully scoped request for pathet evidence.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PathetClaimRequest {
    /// Required software tuning identity.
    pub tuning: String,
    /// Required pathet identity.
    pub pathet: String,
    /// Required source-corpus identity.
    pub corpus: String,
    /// Claim to check without widening the declared scope.
    pub claim: PathetClaim,
}

/// Evidence returned only for a claim inside the declared scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathetClaimEvidence {
    /// Exact tuning identity used.
    pub tuning: &'static str,
    /// Exact pathet identity used.
    pub pathet: &'static str,
    /// Exact corpus identity used.
    pub corpus: &'static str,
    /// Accepted claim.
    pub claim: PathetClaim,
    /// Source keys supporting the bounded model.
    pub source_keys: Vec<&'static str>,
    /// Limit keys that remain attached to the evidence.
    pub modeling_limit_keys: Vec<&'static str>,
}

/// Corpus-bounded teaching context.
#[derive(Clone, Debug, PartialEq)]
pub struct CentralJavaneseTeachingContext {
    tuning: TeachingTuningIdentity,
    pathet: TeachingPathetProfile,
    framework: DirectionalFramework<5>,
    register_functions: Vec<TeachingRegisterFunction>,
}

impl CentralJavaneseTeachingContext {
    /// Return the required software tuning coordinate.
    #[must_use]
    pub const fn tuning(&self) -> &TeachingTuningIdentity {
        &self.tuning
    }

    /// Return the exact pathet profile admitted by the corpus.
    #[must_use]
    pub const fn pathet(&self) -> &TeachingPathetProfile {
        &self.pathet
    }

    /// Return the direction-sensitive modal framework.
    #[must_use]
    pub const fn framework(&self) -> &DirectionalFramework<5> {
        &self.framework
    }

    /// Return documented relative register functions.
    #[must_use]
    pub fn register_functions(&self) -> &[TeachingRegisterFunction] {
        &self.register_functions
    }

    /// Validate a route as a member of the finite teaching corpus.
    ///
    /// # Errors
    ///
    /// Returns an error when the route is not named by this corpus or violates
    /// its register, direction, pole, gesture, or cadence constraints.
    pub fn validate_route(&self, route: &MelodicRoute) -> Result<(), PathetScopeError> {
        if route.name != JAVANESE_TEACHING_ROUTE_ID {
            return Err(PathetScopeError::RouteOutsideCorpus {
                route: route.name.clone(),
                corpus: JAVANESE_TEACHING_CORPUS_ID,
            });
        }
        let diagnostics = self.framework.diagnose(route);
        if diagnostics.is_empty() {
            Ok(())
        } else {
            Err(PathetScopeError::InvalidRoute {
                route: route.name.clone(),
                diagnostics,
            })
        }
    }

    /// Certify one claim without silently broadening tuning, pathet, or corpus.
    ///
    /// # Errors
    ///
    /// Returns a specific scope error for a mismatched identity or unsupported
    /// claim.
    pub fn certify_claim(
        &self,
        request: PathetClaimRequest,
    ) -> Result<PathetClaimEvidence, PathetScopeError> {
        if request.tuning != JAVANESE_TEACHING_TUNING_ID {
            return Err(PathetScopeError::TuningOutsideScope {
                requested: request.tuning,
                supported: JAVANESE_TEACHING_TUNING_ID,
            });
        }
        if request.pathet != JAVANESE_TEACHING_PATHET_ID {
            return Err(PathetScopeError::PathetOutsideScope {
                requested: request.pathet,
                supported: JAVANESE_TEACHING_PATHET_ID,
            });
        }
        if request.corpus != JAVANESE_TEACHING_CORPUS_ID {
            return Err(PathetScopeError::CorpusOutsideScope {
                requested: request.corpus,
                supported: JAVANESE_TEACHING_CORPUS_ID,
            });
        }
        if !self.supports(&request.claim) {
            return Err(PathetScopeError::ClaimOutsideScope {
                claim: request.claim,
                corpus: JAVANESE_TEACHING_CORPUS_ID,
            });
        }
        Ok(PathetClaimEvidence {
            tuning: JAVANESE_TEACHING_TUNING_ID,
            pathet: JAVANESE_TEACHING_PATHET_ID,
            corpus: JAVANESE_TEACHING_CORPUS_ID,
            claim: request.claim,
            source_keys: JAVANESE_PATHET_SOURCES
                .iter()
                .map(|source| source.key)
                .collect(),
            modeling_limit_keys: JAVANESE_PATHET_LIMITS
                .iter()
                .map(|limit| limit.key)
                .collect(),
        })
    }

    fn supports(&self, claim: &PathetClaim) -> bool {
        match claim {
            PathetClaim::RecognitionCadence { gesture } => gesture == "sanga.2.1.6.5",
            PathetClaim::DocumentedSeleh { tone } => {
                self.pathet.documented_seleh.contains(&tone.as_str())
            }
            PathetClaim::RegisterFunction { function } => self
                .register_functions
                .iter()
                .any(|known| known.key == function),
            PathetClaim::DirectionalRoute { route } => route == JAVANESE_TEACHING_ROUTE_ID,
        }
    }
}

/// Explicit failure to support a claim or route.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PathetScopeError {
    /// A claim named another tuning or an unstated ensemble tuning.
    #[error("tuning `{requested}` is outside this context; select `{supported}` explicitly")]
    TuningOutsideScope {
        /// Rejected identity.
        requested: String,
        /// Sole supported identity.
        supported: &'static str,
    },
    /// A claim named another pathet.
    #[error("pathet `{requested}` is outside this context; only `{supported}` is declared")]
    PathetOutsideScope {
        /// Rejected identity.
        requested: String,
        /// Sole supported identity.
        supported: &'static str,
    },
    /// A claim named another teaching or research corpus.
    #[error("corpus `{requested}` is outside this context; only `{supported}` is declared")]
    CorpusOutsideScope {
        /// Rejected identity.
        requested: String,
        /// Sole supported identity.
        supported: &'static str,
    },
    /// The exact claim is not supported by the declared corpus.
    #[error("claim is outside declared corpus `{corpus}`")]
    ClaimOutsideScope {
        /// Rejected claim.
        claim: PathetClaim,
        /// Corpus that rejected it.
        corpus: &'static str,
    },
    /// A route name was not listed in the finite teaching corpus.
    #[error("route `{route}` is outside declared corpus `{corpus}`")]
    RouteOutsideCorpus {
        /// Rejected route.
        route: String,
        /// Corpus that rejected it.
        corpus: &'static str,
    },
    /// A corpus route violated its declared structural constraints.
    #[error("route `{route}` violates the declared directional framework")]
    InvalidRoute {
        /// Rejected route.
        route: String,
        /// Exact structural diagnostics.
        diagnostics: Vec<RouteDiagnostic>,
    },
    /// A built-in declaration violated the generic modal invariants.
    #[error(transparent)]
    Framework(#[from] FrameworkError),
}

/// Construct the corpus-bounded slendro sanga teaching context.
///
/// # Errors
///
/// Returns an error if the built-in data violates the same modal invariants
/// applied to user-defined frameworks.
pub fn central_javanese_slendro_sanga_teaching()
-> Result<CentralJavaneseTeachingContext, PathetScopeError> {
    let framework = DirectionalFramework::new(
        "central_javanese.slendro.sanga.teaching",
        JAVANESE_TEACHING_TUNING_ID,
        0..5,
        0..5,
        vec![
            pole("seleh.1", 0, PoleFunction::Secondary),
            pole("seleh.5", 3, PoleFunction::Primary),
        ],
        vec![CharacteristicGesture {
            name: "sanga.2.1.6.5".into(),
            intervals: vec![-1, -1, -1],
            direction: Some(MelodicDirection::Descending),
        }],
        vec![
            RegisterBand {
                name: "relative.low".into(),
                lowest: -1,
                highest: -1,
            },
            RegisterBand {
                name: "relative.central".into(),
                lowest: 0,
                highest: 0,
            },
            RegisterBand {
                name: "relative.high".into(),
                lowest: 1,
                highest: 1,
            },
            RegisterBand {
                name: "low.to.central".into(),
                lowest: -1,
                highest: 0,
            },
        ],
        vec![Cadence {
            name: "sanga.return.to.5".into(),
            final_pole: "seleh.5".into(),
            suffix_gesture: Some("sanga.2.1.6.5".into()),
        }],
    )?;
    Ok(CentralJavaneseTeachingContext {
        tuning: TeachingTuningIdentity {
            registry_key: JAVANESE_TEACHING_TUNING_ID,
            degree_labels: ["1", "2", "3", "5", "6"],
            cents: [0.0, 231.0, 474.0, 717.0, 955.0],
            scope: "Neume software teaching coordinate only; no real ensemble or universal slendro tuning is asserted.",
        },
        pathet: TeachingPathetProfile {
            identity: JAVANESE_TEACHING_PATHET_ID,
            recognition_mnemonic: ["2", "1", "6", "5"],
            documented_seleh: ["1", "5"],
            recognition_caution: "3",
        },
        framework,
        register_functions: vec![
            TeachingRegisterFunction {
                key: "relative.low.foundation",
                band: "relative.low",
                source_role: "slenthem",
                description: "Relative low-register reference, not an orchestration prescription.",
            },
            TeachingRegisterFunction {
                key: "relative.central.elaboration",
                band: "relative.central",
                source_role: "gender_barung",
                description: "Relative central-register reference, not a cengkok generator.",
            },
            TeachingRegisterFunction {
                key: "relative.high.elaboration",
                band: "relative.high",
                source_role: "gender_panerus",
                description: "Relative high-register reference, not a cengkok generator.",
            },
        ],
    })
}

/// Construct the sole directional route included in the teaching corpus.
///
/// The final movement is the source's elementary `2 1 6 5` recognition
/// mnemonic, represented across the period boundary so its descent remains
/// explicit.
///
/// # Errors
///
/// Returns an error if a built-in movement violates generic route invariants.
pub fn central_javanese_slendro_sanga_route() -> Result<MelodicRoute, FrameworkError> {
    MelodicRoute::new(
        JAVANESE_TEACHING_ROUTE_ID,
        vec![
            RouteMovement::new(
                "establish.low.5",
                MovementKind::Establish {
                    pole: "seleh.5".into(),
                },
                vec![p(3, -1)],
            )?
            .in_register("relative.low"),
            RouteMovement::new(
                "rise.to.central.2",
                MovementKind::Traverse {
                    direction: MelodicDirection::Ascending,
                },
                vec![p(4, -1), p(0, 0), p(1, 0)],
            )?
            .in_register("low.to.central"),
            RouteMovement::new(
                "settle.central.1",
                MovementKind::Dwell {
                    pole: "seleh.1".into(),
                },
                vec![p(2, 0), p(1, 0), p(0, 0)],
            )?
            .in_register("relative.central"),
            RouteMovement::new(
                "cadence.2.1.6.5",
                MovementKind::Cadence {
                    cadence: "sanga.return.to.5".into(),
                },
                vec![p(1, 0), p(0, 0), p(4, -1), p(3, -1)],
            )?
            .in_register("low.to.central"),
        ],
    )
}

fn pole(name: &str, degree: u32, function: PoleFunction) -> MelodicPole {
    MelodicPole {
        name: name.into(),
        degree,
        function,
    }
}

const fn p(degree: u32, register: i16) -> MelodicPosition {
    MelodicPosition::new(degree, register)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(claim: PathetClaim) -> PathetClaimRequest {
        PathetClaimRequest {
            tuning: JAVANESE_TEACHING_TUNING_ID.into(),
            pathet: JAVANESE_TEACHING_PATHET_ID.into(),
            corpus: JAVANESE_TEACHING_CORPUS_ID.into(),
            claim,
        }
    }

    #[test]
    fn corpus_route_satisfies_direction_register_and_cadence_constraints() {
        let context = central_javanese_slendro_sanga_teaching().unwrap();
        let route = central_javanese_slendro_sanga_route().unwrap();
        assert_eq!(
            context.framework().tuning_reference(),
            context.tuning().registry_key
        );
        context.validate_route(&route).unwrap();
    }

    #[test]
    fn evidence_keeps_sources_and_limits_attached() {
        let context = central_javanese_slendro_sanga_teaching().unwrap();
        let evidence = context
            .certify_claim(request(PathetClaim::RecognitionCadence {
                gesture: "sanga.2.1.6.5".into(),
            }))
            .unwrap();
        assert_eq!(evidence.source_keys.len(), JAVANESE_PATHET_SOURCES.len());
        assert_eq!(
            evidence.modeling_limit_keys.len(),
            JAVANESE_PATHET_LIMITS.len()
        );
    }

    #[test]
    fn other_tuning_pathet_corpus_and_claims_are_rejected() {
        let context = central_javanese_slendro_sanga_teaching().unwrap();
        let claim = PathetClaim::DocumentedSeleh { tone: "5".into() };
        let mut wrong = request(claim.clone());
        wrong.tuning = "a_real_ensemble_measurement".into();
        assert!(matches!(
            context.certify_claim(wrong),
            Err(PathetScopeError::TuningOutsideScope { .. })
        ));

        let mut wrong = request(claim.clone());
        wrong.pathet = "central_javanese.slendro.manyura".into();
        assert!(matches!(
            context.certify_claim(wrong),
            Err(PathetScopeError::PathetOutsideScope { .. })
        ));

        let mut wrong = request(claim);
        wrong.corpus = "all_central_javanese_practice".into();
        assert!(matches!(
            context.certify_claim(wrong),
            Err(PathetScopeError::CorpusOutsideScope { .. })
        ));

        assert!(matches!(
            context.certify_claim(request(PathetClaim::DocumentedSeleh { tone: "3".into() })),
            Err(PathetScopeError::ClaimOutsideScope { .. })
        ));
    }

    #[test]
    fn route_name_and_direction_are_both_enforced() {
        let context = central_javanese_slendro_sanga_teaching().unwrap();
        let mut route = central_javanese_slendro_sanga_route().unwrap();
        route.name = "invented.route".into();
        assert!(matches!(
            context.validate_route(&route),
            Err(PathetScopeError::RouteOutsideCorpus { .. })
        ));

        route.name = JAVANESE_TEACHING_ROUTE_ID.into();
        route.movements[1].positions.reverse();
        assert!(matches!(
            context.validate_route(&route),
            Err(PathetScopeError::InvalidRoute { .. })
        ));
    }
}
