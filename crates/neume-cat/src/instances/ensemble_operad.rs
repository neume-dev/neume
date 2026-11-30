//! Role-labelled trees forming the ensemble operad.
//!
//! Every [`EnsembleOp::Ensemble`] has one branch per named role. A fresh
//! scheme puts one [`EnsembleOp::Slot`] below each branch, so its arity is its
//! role count. Operadic composition substitutes a distinct operation into
//! each slot from left to right. This directly represents nested role schemes
//! such as a two-part polos/sangsih split whose two branches are each refined
//! into a second pair.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use panproto_gat::ModelValue;

use crate::laws::ValueRoundTrip;
use crate::traits::Operad;

/// One named branch of an ensemble operation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RoleBranch {
    /// Collision-safe role name at this level.
    pub name: String,
    /// Operation nested below this role.
    pub body: Box<EnsembleOp>,
}

/// A role-labelled operadic tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EnsembleOp {
    /// One open input slot and the operadic identity.
    Slot,
    /// A named ensemble with ordered, uniquely named role branches.
    Ensemble {
        /// Stable scheme name.
        name: String,
        /// Ordered role branches.
        roles: Vec<RoleBranch>,
    },
}

/// Validation failure while constructing an ensemble operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnsembleError {
    /// Scheme names must not be empty.
    EmptySchemeName,
    /// Role names must not be empty.
    EmptyRoleName,
    /// Sibling roles must have distinct names.
    DuplicateRole(String),
}

impl fmt::Display for EnsembleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySchemeName => formatter.write_str("ensemble scheme name must not be empty"),
            Self::EmptyRoleName => formatter.write_str("ensemble role name must not be empty"),
            Self::DuplicateRole(name) => {
                write!(formatter, "duplicate ensemble role name `{name}`")
            }
        }
    }
}

impl Error for EnsembleError {}

impl EnsembleOp {
    /// Construct a role scheme with one open slot under every role.
    ///
    /// # Errors
    ///
    /// Returns [`EnsembleError`] for an empty scheme name, an empty role name,
    /// or duplicate sibling role names.
    pub fn scheme<I, S>(name: impl Into<String>, roles: I) -> Result<Self, EnsembleError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let name = name.into();
        if name.is_empty() {
            return Err(EnsembleError::EmptySchemeName);
        }
        let mut seen = BTreeSet::new();
        let mut branches = Vec::new();
        for role in roles {
            let role = role.into();
            if role.is_empty() {
                return Err(EnsembleError::EmptyRoleName);
            }
            if !seen.insert(role.clone()) {
                return Err(EnsembleError::DuplicateRole(role));
            }
            branches.push(RoleBranch {
                name: role,
                body: Box::new(Self::Slot),
            });
        }
        Ok(Self::Ensemble {
            name,
            roles: branches,
        })
    }

    /// Number of open slots in this operation.
    #[must_use]
    pub fn arity(&self) -> usize {
        match self {
            Self::Slot => 1,
            Self::Ensemble { roles, .. } => roles.iter().map(|role| role.body.arity()).sum(),
        }
    }

    /// Fully qualified leaf-role paths, in operadic input order.
    #[must_use]
    pub fn role_paths(&self) -> Vec<String> {
        fn visit(operation: &EnsembleOp, prefix: &str, paths: &mut Vec<String>) {
            match operation {
                EnsembleOp::Slot => paths.push(prefix.to_owned()),
                EnsembleOp::Ensemble { roles, .. } => {
                    for role in roles {
                        let path = if prefix.is_empty() {
                            role.name.clone()
                        } else {
                            format!("{prefix}.{}", role.name)
                        };
                        visit(&role.body, &path, paths);
                    }
                }
            }
        }
        let mut paths = Vec::new();
        visit(self, "", &mut paths);
        paths
    }

    /// Substitute one operation into every open slot.
    #[must_use]
    pub fn nest(&self, inner: &Self) -> Self {
        let inners = vec![inner.clone(); self.arity()];
        EnsembleOperad::compose(self, &inners)
    }

    fn substitute<I>(self, replacements: &mut I) -> Self
    where
        I: Iterator<Item = Self>,
    {
        match self {
            Self::Slot => replacements
                .next()
                .expect("operad composition validates replacement arity"),
            Self::Ensemble { name, roles } => Self::Ensemble {
                name,
                roles: roles
                    .into_iter()
                    .map(|role| RoleBranch {
                        name: role.name,
                        body: Box::new(role.body.substitute(replacements)),
                    })
                    .collect(),
            },
        }
    }
}

/// Operad of nested, named ensemble-role schemes.
#[derive(Clone, Copy, Debug, Default)]
pub struct EnsembleOperad;

impl Operad for EnsembleOperad {
    type Op = EnsembleOp;

    fn arity(operation: &Self::Op) -> usize {
        operation.arity()
    }

    fn id() -> Self::Op {
        EnsembleOp::Slot
    }

    fn compose(outer: &Self::Op, inners: &[Self::Op]) -> Self::Op {
        assert_eq!(
            outer.arity(),
            inners.len(),
            "ensemble-operad composition arity mismatch"
        );
        let mut replacements = inners.iter().cloned();
        let result = outer.clone().substitute(&mut replacements);
        debug_assert!(replacements.next().is_none());
        result
    }
}

impl ValueRoundTrip for EnsembleOp {
    fn to_modelvalue(&self) -> ModelValue {
        match self {
            Self::Slot => ModelValue::Str("slot".to_owned()),
            Self::Ensemble { name, roles } => ModelValue::List(vec![
                ModelValue::Str("ensemble".to_owned()),
                ModelValue::Str(name.clone()),
                ModelValue::List(
                    roles
                        .iter()
                        .map(|role| {
                            ModelValue::List(vec![
                                ModelValue::Str(role.name.clone()),
                                role.body.to_modelvalue(),
                            ])
                        })
                        .collect(),
                ),
            ]),
        }
    }

    fn from_modelvalue(value: &ModelValue) -> Result<Self, String> {
        match value {
            ModelValue::Str(tag) if tag == "slot" => Ok(Self::Slot),
            ModelValue::List(fields) if fields.len() == 3 => {
                let ModelValue::Str(tag) = &fields[0] else {
                    return Err("ensemble tag must be a string".to_owned());
                };
                if tag != "ensemble" {
                    return Err(format!("unknown ensemble tag `{tag}`"));
                }
                let ModelValue::Str(name) = &fields[1] else {
                    return Err("ensemble name must be a string".to_owned());
                };
                if name.is_empty() {
                    return Err("ensemble scheme name must not be empty".to_owned());
                }
                let ModelValue::List(encoded_roles) = &fields[2] else {
                    return Err("ensemble roles must be a list".to_owned());
                };
                let mut roles = Vec::with_capacity(encoded_roles.len());
                let mut seen = BTreeSet::new();
                for encoded in encoded_roles {
                    let ModelValue::List(branch) = encoded else {
                        return Err("ensemble role must be a pair".to_owned());
                    };
                    let [ModelValue::Str(role_name), body] = branch.as_slice() else {
                        return Err("ensemble role must contain a name and body".to_owned());
                    };
                    if role_name.is_empty() {
                        return Err("ensemble role name must not be empty".to_owned());
                    }
                    if !seen.insert(role_name.clone()) {
                        return Err(format!("duplicate ensemble role name `{role_name}`"));
                    }
                    roles.push(RoleBranch {
                        name: role_name.clone(),
                        body: Box::new(Self::from_modelvalue(body)?),
                    });
                }
                Ok(Self::Ensemble {
                    name: name.clone(),
                    roles,
                })
            }
            other => Err(format!("malformed ensemble operation {other:?}")),
        }
    }
}

/// Finite role-tree carrier used by the bundled `check_model` certification.
#[must_use]
pub fn finite_carrier() -> Vec<EnsembleOp> {
    let pair = EnsembleOp::scheme("pair", ["left", "right"]).expect("valid built-in scheme");
    let solo = EnsembleOp::scheme("solo", ["lead"]).expect("valid built-in scheme");
    let quartet = EnsembleOperad::compose(&pair, &[pair.clone(), pair.clone()]);
    vec![EnsembleOp::Slot, solo, pair, quartet]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_scheme_arity_is_role_count() {
        let operation = EnsembleOp::scheme("kotekan", ["polos", "sangsih"]).expect("valid roles");
        assert_eq!(operation.arity(), 2);
        assert_eq!(operation.role_paths(), ["polos", "sangsih"]);
    }

    #[test]
    fn duplicate_sibling_roles_are_rejected() {
        assert_eq!(
            EnsembleOp::scheme("bad", ["polos", "polos"]),
            Err(EnsembleError::DuplicateRole("polos".to_owned()))
        );
    }

    #[test]
    fn nested_pair_exposes_four_collision_safe_paths() {
        let pair = EnsembleOp::scheme("kotekan_telu", ["polos", "sangsih"]).expect("valid roles");
        let doubling = EnsembleOp::scheme("doubling", ["low", "high"]).expect("valid roles");
        let nested = EnsembleOperad::compose(&pair, &[doubling.clone(), doubling]);
        assert_eq!(
            nested.role_paths(),
            ["polos.low", "polos.high", "sangsih.low", "sangsih.high"]
        );
    }

    #[test]
    fn value_round_trip_preserves_nested_roles() {
        for operation in finite_carrier() {
            assert_eq!(
                EnsembleOp::from_modelvalue(&operation.to_modelvalue()).unwrap(),
                operation
            );
        }
    }
}
