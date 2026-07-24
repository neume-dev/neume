//! Layered, user-loadable genre sources.
//!
//! [`GenreRegistry`] treats the built-in registry and each loaded
//! pack as an ordered diagram. A name resolves by folding its
//! contributions left-to-right through the existing genre pushout.
//! The free [`crate::genre::genre`] API remains a built-in-only view.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use neume_features::{
    ControlFeatures, FormFeatures, GrooveFeatures, InteractionFeatures, MotifFeatures,
    PitchFeatures, RhythmFeatures, SpaceFeatures, TimbreFeatures,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::compose::{
    ComposeError, compose_genres_with_fallible_resolver, pushout, pushout_genres,
};
use crate::conflict_policies::policy;
use crate::genre::{GENRES, Genre};

/// Optional named recipe values carried by a genre pack.
///
/// Recipe entries use the same serde shapes as their corresponding
/// feature structs. Registry lookups fold same-name entries using
/// the policy attached to each layer.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RecipeBundle {
    /// Pitch-axis recipes.
    pub pitch: HashMap<String, PitchFeatures>,
    /// Rhythm-axis recipes.
    pub rhythm: HashMap<String, RhythmFeatures>,
    /// Form-axis recipes.
    pub form: HashMap<String, FormFeatures>,
    /// Motif-axis recipes.
    pub motif: HashMap<String, MotifFeatures>,
    /// Interaction-axis recipes.
    pub interaction: HashMap<String, InteractionFeatures>,
    /// Timbre-axis recipes.
    pub timbre: HashMap<String, TimbreFeatures>,
    /// Space-axis recipes.
    pub space: HashMap<String, SpaceFeatures>,
    /// Control-axis recipes.
    pub control: HashMap<String, ControlFeatures>,
    /// Groove-axis recipes.
    pub groove: HashMap<String, GrooveFeatures>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct PackMetadata {
    name: String,
    version: Option<String>,
    policy: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PackDocument {
    #[serde(default)]
    pack: PackMetadata,
    #[serde(default, rename = "genre")]
    genres: Vec<Genre>,
    #[serde(default)]
    recipes: RecipeBundle,
}

#[derive(Clone, Debug)]
struct GenreLayer {
    name: String,
    version: Option<String>,
    digest: [u8; 32],
    policy: Option<String>,
    genres: HashMap<String, Genre>,
    recipes: RecipeBundle,
}

/// Read-only provenance for one registry layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenreLayerInfo {
    /// Pack name, or `builtin` for layer zero.
    pub name: String,
    /// Optional pack-authored version.
    pub version: Option<String>,
    /// SHA-256 of the exact source bytes; zero for the built-in layer.
    pub digest: [u8; 32],
    /// Conflict policy used while folding this layer.
    pub policy: Option<String>,
    /// Genre names contributed by this layer, sorted lexically.
    pub genres: Vec<String>,
}

/// Summary returned after a pack is loaded and validated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackReport {
    /// Pack name.
    pub name: String,
    /// Optional pack-authored version.
    pub version: Option<String>,
    /// SHA-256 of the exact pack file bytes.
    pub digest: [u8; 32],
    /// Effective conflict policy.
    pub policy: Option<String>,
    /// Newly introduced genre names.
    pub added: Vec<String>,
    /// Names merged with an earlier layer.
    pub merged: Vec<String>,
}

/// Failures while parsing or validating a genre pack.
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// The file could not be read.
    #[error("cannot read genre pack `{path}`: {source}")]
    Io {
        /// Requested path.
        path: String,
        /// Underlying I/O failure.
        source: std::io::Error,
    },
    /// TOML did not match the data-only pack schema.
    #[error("invalid genre pack TOML: {0}")]
    Toml(#[from] toml::de::Error),
    /// A pack was not valid UTF-8.
    #[error("genre pack is not UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),
    /// A genre has no registry key.
    #[error("genre pack contains a genre with an empty name")]
    EmptyGenreName,
    /// A pack repeats a genre name in the same layer.
    #[error("genre pack contains duplicate genre `{0}`")]
    DuplicateGenre(String),
    /// A named conflict policy is not registered.
    #[error("unknown conflict policy `{0}`")]
    UnknownPolicy(String),
    /// A refinement edge points outside the layered registry.
    #[error("genre `{genre}` refines unresolved genre `{target}`")]
    UnresolvedRefines {
        /// Genre containing the edge.
        genre: String,
        /// Missing target.
        target: String,
    },
    /// Existing pushout or refinement-cycle validation failed.
    #[error(transparent)]
    Compose(#[from] ComposeError),
}

/// Built-in genres followed by zero or more user-pack layers.
#[derive(Clone, Debug)]
pub struct GenreRegistry {
    layers: Vec<GenreLayer>,
}

impl GenreRegistry {
    /// Construct a registry whose only source is the existing static
    /// [`GENRES`] map.
    #[must_use]
    pub fn builtin() -> Self {
        let genres = GENRES
            .iter()
            .map(|(name, genre)| ((*name).to_owned(), genre.clone()))
            .collect();
        Self {
            layers: vec![GenreLayer {
                name: "builtin".to_owned(),
                version: None,
                digest: [0; 32],
                policy: None,
                genres,
                recipes: RecipeBundle::default(),
            }],
        }
    }

    /// Load, validate, and append one TOML pack.
    ///
    /// `policy` overrides the pack's `[pack].policy`; when neither is
    /// present, the existing `take_right` default applies.
    pub fn load_pack(
        &mut self,
        path: &Path,
        policy_override: Option<&str>,
    ) -> Result<PackReport, PackError> {
        let bytes = fs::read(path).map_err(|source| PackError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let text = std::str::from_utf8(&bytes)?;
        let document: PackDocument = toml::from_str(text)?;
        let effective_policy = policy_override
            .map(str::to_owned)
            .or(document.pack.policy.clone());
        if let Some(name) = effective_policy.as_deref()
            && policy(name).is_none()
        {
            return Err(PackError::UnknownPolicy(name.to_owned()));
        }

        let mut genres = HashMap::with_capacity(document.genres.len());
        for genre in document.genres {
            if genre.name.trim().is_empty() {
                return Err(PackError::EmptyGenreName);
            }
            let name = genre.name.clone();
            if genres.insert(name.clone(), genre).is_some() {
                return Err(PackError::DuplicateGenre(name));
            }
        }

        let prior_names: BTreeSet<String> = self.list().into_iter().collect();
        let pack_name = if document.pack.name.trim().is_empty() {
            path.file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("unnamed")
                .to_owned()
        } else {
            document.pack.name
        };
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let mut contributed: Vec<String> = genres.keys().cloned().collect();
        contributed.sort();

        self.layers.push(GenreLayer {
            name: pack_name.clone(),
            version: document.pack.version.clone(),
            digest,
            policy: effective_policy.clone(),
            genres,
            recipes: document.recipes,
        });

        if let Err(error) = self.validate() {
            self.layers.pop();
            return Err(error);
        }

        let (mut added, mut merged) = (Vec::new(), Vec::new());
        for name in contributed {
            if prior_names.contains(&name) {
                merged.push(name);
            } else {
                added.push(name);
            }
        }

        Ok(PackReport {
            name: pack_name,
            version: document.pack.version,
            digest,
            policy: effective_policy,
            added,
            merged,
        })
    }

    /// Fallibly resolve a raw genre by folding every same-name
    /// contribution through [`pushout_genres`] in layer order.
    pub fn try_resolve(&self, name: &str) -> Result<Option<Genre>, ComposeError> {
        let mut resolved: Option<Genre> = None;
        for layer in &self.layers {
            let Some(contribution) = layer.genres.get(name) else {
                continue;
            };
            resolved = Some(match resolved {
                None => contribution.clone(),
                Some(current) => {
                    pushout_genres(&current, contribution, name, layer.policy.as_deref())?
                }
            });
        }
        Ok(resolved)
    }

    /// Resolve a raw genre, returning `None` for an unknown name or a
    /// failed layer pushout.
    ///
    /// New code that must distinguish lookup misses from policy or
    /// pushout failures should use [`Self::try_resolve`].
    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<Genre> {
        self.try_resolve(name).ok().flatten()
    }

    /// Compose genres after expanding refinement edges across every
    /// loaded layer.
    pub fn compose(
        &self,
        names: &[&str],
        result_name: Option<&str>,
        policy: Option<&str>,
    ) -> Result<Genre, ComposeError> {
        compose_genres_with_fallible_resolver(names, result_name, policy, |name| {
            self.try_resolve(name)
        })
    }

    /// List every resolvable genre name in lexical order.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        let mut names: BTreeSet<String> = BTreeSet::new();
        for layer in &self.layers {
            names.extend(layer.genres.keys().cloned());
        }
        names.into_iter().collect()
    }

    /// Return ordered provenance for all sources.
    #[must_use]
    pub fn layers(&self) -> Vec<GenreLayerInfo> {
        self.layers
            .iter()
            .map(|layer| {
                let mut genres: Vec<String> = layer.genres.keys().cloned().collect();
                genres.sort();
                GenreLayerInfo {
                    name: layer.name.clone(),
                    version: layer.version.clone(),
                    digest: layer.digest,
                    policy: layer.policy.clone(),
                    genres,
                }
            })
            .collect()
    }

    /// Resolve a pack-local pitch recipe across the layer order.
    pub fn pitch_recipe(&self, name: &str) -> Result<Option<PitchFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.pitch)
    }

    /// Resolve a pack-local rhythm recipe across the layer order.
    pub fn rhythm_recipe(&self, name: &str) -> Result<Option<RhythmFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.rhythm)
    }

    /// Resolve a pack-local form recipe across the layer order.
    pub fn form_recipe(&self, name: &str) -> Result<Option<FormFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.form)
    }

    /// Resolve a pack-local motif recipe across the layer order.
    pub fn motif_recipe(&self, name: &str) -> Result<Option<MotifFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.motif)
    }

    /// Resolve a pack-local interaction recipe across the layer order.
    pub fn interaction_recipe(
        &self,
        name: &str,
    ) -> Result<Option<InteractionFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.interaction)
    }

    /// Resolve a pack-local timbre recipe across the layer order.
    pub fn timbre_recipe(&self, name: &str) -> Result<Option<TimbreFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.timbre)
    }

    /// Resolve a pack-local space recipe across the layer order.
    pub fn space_recipe(&self, name: &str) -> Result<Option<SpaceFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.space)
    }

    /// Resolve a pack-local control recipe across the layer order.
    pub fn control_recipe(&self, name: &str) -> Result<Option<ControlFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.control)
    }

    /// Resolve a pack-local groove recipe across the layer order.
    pub fn groove_recipe(&self, name: &str) -> Result<Option<GrooveFeatures>, ComposeError> {
        self.resolve_recipe(name, |bundle| &bundle.groove)
    }

    fn resolve_recipe<T, F>(&self, name: &str, select: F) -> Result<Option<T>, ComposeError>
    where
        T: Clone + Default + serde::Serialize + serde::de::DeserializeOwned,
        F: Fn(&RecipeBundle) -> &HashMap<String, T>,
    {
        let mut resolved: Option<T> = None;
        for layer in &self.layers {
            let Some(contribution) = select(&layer.recipes).get(name) else {
                continue;
            };
            resolved = Some(match resolved {
                None => contribution.clone(),
                Some(current) => pushout(&current, contribution, layer.policy.as_deref())?,
            });
        }
        Ok(resolved)
    }

    fn validate(&self) -> Result<(), PackError> {
        let names = self.list();
        for name in &names {
            let genre = self
                .try_resolve(name)?
                .ok_or_else(|| ComposeError::Unknown(name.clone()))?;
            for target in &genre.refines {
                if self.try_resolve(target)?.is_none() {
                    return Err(PackError::UnresolvedRefines {
                        genre: name.clone(),
                        target: target.clone(),
                    });
                }
            }
        }

        for name in &names {
            self.compose(&[name], None, None)?;
        }
        Ok(())
    }
}

impl Default for GenreRegistry {
    fn default() -> Self {
        Self::builtin()
    }
}
