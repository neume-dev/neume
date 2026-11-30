//! Package-aware elaboration, structural type checking, expansion, and linting.
//!
//! Parsing deliberately knows nothing about chords, modes, strokes, rhythmic
//! cycles, or any other musical domain.  This module is the next compiler
//! phase: it resolves explicit package imports against a frozen public
//! registry, elaborates generic expressions into qualified core terms, checks
//! their structural sorts before scheduling, and emits stable expansion text
//! plus a source-to-core identity map.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use neume_package::{
    ComponentContract, ComponentKind, ComponentRequest, PackageContract, PackageId, PackageValue,
    PackageVersion, RegistrySnapshot, StableKey,
};
use neume_transform::FocusName;
use serde::{Deserialize, Serialize};

use crate::ast::{Expr, PackageUse, Program, Span, Stmt, TypeExpr, ValueParam};

/// A structurally inferred DSL type.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum DslType {
    /// Type could not yet be refined.
    Unknown,
    /// Unit value.
    Unit,
    /// Boolean value.
    Bool,
    /// Integral value.
    Integer,
    /// UTF-8 text. Text never acquires domain meaning implicitly.
    Text,
    /// Enum-like source symbol.
    Symbol,
    /// A type variable in an explicitly generic definition.
    Variable(String),
    /// Homogeneous list.
    List(Box<Self>),
    /// Heterogeneous product.
    Tuple(Vec<Self>),
    /// Open structural record.
    Record(BTreeMap<String, Self>),
    /// Package-defined object sort.
    Domain {
        /// Exact package identity and version.
        package: String,
        /// Stable object-sort key.
        sort: String,
    },
    /// First-class typed transform.
    Transform {
        /// Accepted source sort.
        source: Box<Self>,
        /// Produced target sort.
        target: Box<Self>,
    },
    /// First-class domain constraint.
    Constraint(Box<Self>),
    /// First-class deterministic choice policy.
    Policy(Box<Self>),
    /// First-class realizer from domain value to an implementation-defined
    /// result sort.
    Realizer {
        /// Accepted value sort.
        source: Box<Self>,
        /// Result sort.
        target: Box<Self>,
    },
    /// Checked request bundling a value, realizer, constraints, policy, and
    /// deterministic seed.
    RealizationRequest {
        /// Source domain sort.
        source: Box<Self>,
        /// Requested result sort.
        target: Box<Self>,
    },
    /// Generic function.
    Function {
        /// Parameter types.
        parameters: Vec<Self>,
        /// Result type.
        result: Box<Self>,
    },
}

impl fmt::Display for DslType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => formatter.write_str("_"),
            Self::Unit => formatter.write_str("Unit"),
            Self::Bool => formatter.write_str("Bool"),
            Self::Integer => formatter.write_str("Integer"),
            Self::Text => formatter.write_str("String"),
            Self::Symbol => formatter.write_str("Symbol"),
            Self::Variable(name) => formatter.write_str(name),
            Self::List(item) => write!(formatter, "List[{item}]"),
            Self::Tuple(items) => write!(
                formatter,
                "({})",
                items
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Record(fields) => write!(
                formatter,
                "{{{}}}",
                fields
                    .iter()
                    .map(|(name, ty)| format!("{name}: {ty}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Domain { package, sort } => write!(formatter, "{package}::{sort}"),
            Self::Transform { source, target } => {
                write!(formatter, "Transform[{source}, {target}]")
            }
            Self::Constraint(source) => write!(formatter, "Constraint[{source}]"),
            Self::Policy(source) => write!(formatter, "Policy[{source}]"),
            Self::Realizer { source, target } => write!(formatter, "Realizer[{source}, {target}]"),
            Self::RealizationRequest { source, target } => {
                write!(formatter, "RealizationRequest[{source}, {target}]")
            }
            Self::Function { parameters, result } => write!(
                formatter,
                "({}) -> {result}",
                parameters
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

/// Coarse effect class visible in diagnostics and expansion.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum EffectClass {
    /// Total, deterministic, pure operation.
    Pure,
    /// May reject values in its declared source sort.
    Partial,
    /// Selects among multiple valid answers.
    Relational,
    /// Optimizes an objective.
    Optimizing,
    /// Consumes deterministic random state.
    Stochastic,
    /// Requires live interaction.
    Interactive,
    /// Operates over continuous time.
    Continuous,
    /// Package-declared capability not recognized as one of the standard
    /// classes.
    Capability(String),
}

impl fmt::Display for EffectClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pure => formatter.write_str("pure"),
            Self::Partial => formatter.write_str("partial"),
            Self::Relational => formatter.write_str("relational"),
            Self::Optimizing => formatter.write_str("optimizing"),
            Self::Stochastic => formatter.write_str("stochastic"),
            Self::Interactive => formatter.write_str("interactive"),
            Self::Continuous => formatter.write_str("continuous"),
            Self::Capability(key) => formatter.write_str(key),
        }
    }
}

/// Fully qualified, reproducible package component identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualifiedComponent {
    /// Canonical package id.
    pub package: String,
    /// Exact package version.
    pub version: PackageVersion,
    /// Stable component key.
    pub component: String,
    /// Selected theory dependencies.
    pub theories: Vec<String>,
    /// Selected model dependencies.
    pub models: Vec<String>,
    /// Public extension category.
    pub kind: ComponentKind,
    /// Human-readable package contract summary.
    pub summary: String,
}

impl fmt::Display for QualifiedComponent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}@{}::{}",
            self.package, self.version, self.component
        )
    }
}

/// One elaborated expression.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreExpr {
    /// Stable identity derived from canonical core content.
    pub id: String,
    /// Source provenance.
    pub span: Span,
    /// Inferred structural type.
    pub ty: DslType,
    /// Visible effect classes.
    pub effects: BTreeSet<EffectClass>,
    /// Elaborated form.
    pub form: CoreForm,
    /// Compile-time package value, when the expression is fully structural.
    pub value: Option<PackageValue>,
}

/// Elaborated core forms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CoreForm {
    /// Portable literal.
    Literal(PackageValue),
    /// Local reference.
    Reference(String),
    /// Package component as a first-class value or invoked constructor.
    Component {
        /// Exact public component.
        identity: QualifiedComponent,
        /// Positional arguments.
        arguments: Vec<CoreExpr>,
        /// Canonically sorted named arguments.
        parameters: BTreeMap<String, CoreExpr>,
    },
    /// Ordered list.
    List(Vec<CoreExpr>),
    /// Structural record.
    Record(BTreeMap<String, CoreExpr>),
    /// Apply a transform to a value.
    Apply {
        /// Input value.
        value: Box<CoreExpr>,
        /// Typed transform.
        transform: Box<CoreExpr>,
    },
    /// Sequential transform composition.
    Sequential {
        /// First transform.
        first: Box<CoreExpr>,
        /// Second transform.
        second: Box<CoreExpr>,
    },
    /// Parallel transform composition.
    Parallel {
        /// Left transform.
        left: Box<CoreExpr>,
        /// Right transform.
        right: Box<CoreExpr>,
    },
    /// Lawful structural focus reference.
    Focus {
        /// Focus name validated by the transform abstraction.
        name: FocusName,
        /// Exact certified model key expected to own the optic.
        model: String,
        /// Focused inner transform.
        transform: Box<CoreExpr>,
    },
    /// Explicit local theory/model selection.
    Context {
        /// Selected theory.
        theory: Option<String>,
        /// Selected model.
        model: Option<String>,
        /// Inner expression.
        value: Box<CoreExpr>,
    },
    /// Checked realization request.
    Realize {
        /// Domain value.
        value: Box<CoreExpr>,
        /// Selected realizer.
        realizer: Box<CoreExpr>,
        /// Optional policy.
        policy: Option<Box<CoreExpr>>,
        /// Constraints.
        constraints: Vec<CoreExpr>,
        /// Deterministic seed.
        seed: u64,
    },
    /// Local generic function.
    Function {
        /// Parameters with inferred/declared types.
        parameters: Vec<(String, DslType)>,
        /// Elaborated body.
        body: Box<CoreExpr>,
    },
    /// Local function invocation.
    Call {
        /// Function name.
        function: String,
        /// Arguments.
        arguments: Vec<CoreExpr>,
    },
}

/// Mapping from source ranges to stable core identities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceCoreIdentity {
    /// Source range.
    pub source: Span,
    /// Stable core id.
    pub core_id: String,
}

/// One domain-aware compile diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileDiagnostic {
    /// Stable machine-readable code.
    pub code: Box<str>,
    /// Primary source range.
    pub primary: Span,
    /// Human-readable problem statement.
    pub message: Box<str>,
    /// Package/component applicability, when relevant.
    pub applicability: Option<Box<str>>,
    /// Concrete corrective action.
    pub remediation: Option<Box<str>>,
    /// Expanded core secondary view, when a partial term exists.
    pub expanded_core: Option<Box<str>>,
}

impl fmt::Display for CompileDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)?;
        if let Some(applicability) = &self.applicability {
            write!(formatter, "\n  applies to: {applicability}")?;
        }
        if let Some(remediation) = &self.remediation {
            write!(formatter, "\n  help: {remediation}")?;
        }
        if let Some(core) = &self.expanded_core {
            write!(formatter, "\n  expanded: {core}")?;
        }
        Ok(())
    }
}

/// Conservative source lint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileLint {
    /// Stable lint key.
    pub code: String,
    /// Source range.
    pub span: Span,
    /// Explanation.
    pub message: String,
    /// Known package abstraction that can replace the low-level spelling.
    pub abstraction: QualifiedComponent,
}

/// A fully elaborated program.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpandedProgram {
    /// Exact imported packages.
    pub packages: Vec<(String, PackageVersion, String)>,
    /// Elaborated definitions in source order.
    pub definitions: Vec<(String, CoreExpr)>,
    /// Source-to-core identities.
    pub identities: Vec<SourceCoreIdentity>,
    /// Conservative lints.
    pub lints: Vec<CompileLint>,
}

impl ExpandedProgram {
    /// Stable, implementation-independent semantic expansion.
    ///
    /// Source coordinates are intentionally excluded: formatting may move an
    /// expression without changing the elaborated term or its identity. Use
    /// [`Self::annotated`] when a presentation-oriented source-to-core map is
    /// required alongside this canonical form.
    #[must_use]
    pub fn canonical(&self) -> String {
        let mut lines = Vec::new();
        for (package, version, alias) in &self.packages {
            lines.push(format!("use {package}@{version} as {alias}"));
        }
        for (name, expression) in &self.definitions {
            lines.push(format!(
                "def {name} : {} = {}",
                expression.ty,
                expression.canonical()
            ));
        }
        lines.join("\n")
    }

    /// Semantic expansion annotated with the current source-to-core map.
    ///
    /// Unlike [`Self::canonical`], this diagnostic view is expected to change
    /// when formatting moves source ranges. Core IDs remain stable and keep
    /// those presentation coordinates connected to the same semantic terms.
    #[must_use]
    pub fn annotated(&self) -> String {
        let mut lines = Vec::new();
        let canonical = self.canonical();
        if !canonical.is_empty() {
            lines.push(canonical);
        }
        let mut identities = self.identities.iter().collect::<Vec<_>>();
        identities.sort_by(|left, right| {
            (left.source.start, left.source.end, left.core_id.as_str()).cmp(&(
                right.source.start,
                right.source.end,
                right.core_id.as_str(),
            ))
        });
        identities.dedup_by(|left, right| {
            left.source.start == right.source.start
                && left.source.end == right.source.end
                && left.core_id == right.core_id
        });
        lines.extend(identities.into_iter().map(|identity| {
            format!(
                "source[{}..{}] => {}",
                identity.source.start, identity.source.end, identity.core_id
            )
        }));
        lines.join("\n")
    }
}

impl fmt::Display for ExpandedProgram {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.canonical())
    }
}

#[derive(Clone)]
struct ResolvedComponent {
    identity: QualifiedComponent,
    contract: ComponentContract,
    key: StableKey,
}

#[derive(Clone)]
struct PackageBinding {
    id: PackageId,
    version: PackageVersion,
}

#[derive(Clone)]
struct Binding {
    ty: DslType,
    core: Option<CoreExpr>,
}

/// Package-aware control-side compiler.
pub struct Compiler<'registry> {
    registry: &'registry RegistrySnapshot,
    packages: BTreeMap<String, PackageBinding>,
    exposed: BTreeMap<String, ResolvedComponent>,
    signatures: BTreeMap<String, DslType>,
    bindings: BTreeMap<String, Binding>,
    identities: Vec<SourceCoreIdentity>,
    lints: Vec<CompileLint>,
}

impl<'registry> Compiler<'registry> {
    /// Compile against one immutable, validated registry snapshot.
    #[must_use]
    pub fn new(registry: &'registry RegistrySnapshot) -> Self {
        Self {
            registry,
            packages: BTreeMap::new(),
            exposed: BTreeMap::new(),
            signatures: BTreeMap::new(),
            bindings: BTreeMap::new(),
            identities: Vec::new(),
            lints: Vec::new(),
        }
    }

    /// Resolve imports, infer/check every generic definition, and produce a
    /// stable executable expansion.
    ///
    /// All errors are returned together in source order where possible.
    /// No scheduler or realizer is entered when elaboration fails.
    pub fn elaborate(
        mut self,
        program: &Program,
    ) -> Result<ExpandedProgram, Vec<CompileDiagnostic>> {
        let mut diagnostics = Vec::new();

        for statement in &program.statements {
            if let Stmt::UseDecl(package_use) = statement
                && let Err(diagnostic) = self.import(package_use)
            {
                diagnostics.push(diagnostic);
            }
        }
        for statement in &program.statements {
            if let Stmt::TypeSignatureDecl {
                span,
                name,
                annotation,
            } = statement
            {
                match self.resolve_type(annotation) {
                    Ok(ty) => {
                        if self.signatures.insert(name.clone(), ty).is_some() {
                            diagnostics.push(CompileDiagnostic::new(
                                "dsl.duplicate-signature",
                                *span,
                                format!("`{name}` has more than one type signature"),
                            ));
                        }
                    }
                    Err(diagnostic) => diagnostics.push(diagnostic),
                }
            }
        }

        let mut definitions = Vec::new();
        for statement in &program.statements {
            let outcome = match statement {
                Stmt::ValueDecl {
                    span,
                    name,
                    params,
                    value,
                } => self.compile_definition(name, params, value, *span),
                _ => continue,
            };
            match outcome {
                Ok((name, core)) => definitions.push((name, core)),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }

        if diagnostics.is_empty() {
            Ok(ExpandedProgram {
                packages: self
                    .packages
                    .iter()
                    .map(|(alias, binding)| {
                        (
                            binding.id.as_str().to_owned(),
                            binding.version,
                            alias.clone(),
                        )
                    })
                    .collect(),
                definitions,
                identities: self.identities,
                lints: self.lints,
            })
        } else {
            Err(diagnostics)
        }
    }

    fn import(&mut self, package_use: &PackageUse) -> Result<(), CompileDiagnostic> {
        let package_text = package_use.package.join(".");
        let id = PackageId::new(package_text.clone()).map_err(|error| {
            CompileDiagnostic::new(
                "dsl.invalid-package",
                package_use.span,
                format!("invalid package id `{package_text}`: {error}"),
            )
        })?;
        let contract = self.registry.package(&id).ok_or_else(|| {
            let available = self
                .registry
                .projection()
                .packages
                .into_iter()
                .map(|package| package.id)
                .collect::<Vec<_>>()
                .join(", ");
            CompileDiagnostic::new(
                "dsl.package-not-installed",
                package_use.span,
                format!("package `{id}` is not installed in this registry snapshot"),
            )
            .with_applicability(format!("installed packages: {available}"))
            .with_remediation("install the exact package, or correct the `use` package id")
        })?;
        let alias = if package_use.alias.is_empty() {
            package_use
                .package
                .last()
                .cloned()
                .unwrap_or_else(|| package_text.clone())
        } else {
            package_use.alias.clone()
        };
        if let Some(previous) = self.packages.get(&alias) {
            return Err(CompileDiagnostic::new(
                "dsl.package-alias-collision",
                package_use.span,
                format!("package alias `{alias}` already denotes `{}`", previous.id),
            )
            .with_remediation("choose a distinct `as` alias"));
        }
        self.packages.insert(
            alias,
            PackageBinding {
                id: id.clone(),
                version: contract.version,
            },
        );

        for exposed in &package_use.exposing {
            let component = resolve_in_contract(contract, exposed).map_err(|candidates| {
                CompileDiagnostic::new(
                    "dsl.unknown-exposed-component",
                    package_use.span,
                    format!("package `{id}` does not expose an unambiguous `{exposed}`"),
                )
                .with_applicability(format!("package vocabulary: {}", candidates.join(", ")))
                .with_remediation("use a listed component name or keep it package-qualified")
            })?;
            let resolved = resolved_component(contract, component);
            if let Some(previous) = self.exposed.get(exposed) {
                return Err(CompileDiagnostic::new(
                    "dsl.exposed-name-collision",
                    package_use.span,
                    format!(
                        "`{exposed}` is exposed by both `{}` and `{}`",
                        previous.identity.package, id
                    ),
                )
                .with_remediation(
                    "remove one `exposing` entry and use both components by package qualifier",
                ));
            }
            self.exposed.insert(exposed.clone(), resolved);
        }
        Ok(())
    }

    fn resolve_type(&self, source: &TypeExpr) -> Result<DslType, CompileDiagnostic> {
        let name = source.path.join(".");
        let arguments = source
            .arguments
            .iter()
            .map(|argument| self.resolve_type(argument))
            .collect::<Result<Vec<_>, _>>()?;
        let arity = |expected: usize| {
            if arguments.len() == expected {
                Ok(())
            } else {
                Err(CompileDiagnostic::new(
                    "dsl.type-arity",
                    source.span,
                    format!(
                        "`{name}` expects {expected} type argument(s), found {}",
                        arguments.len()
                    ),
                ))
            }
        };
        match name.as_str() {
            "Unit" => {
                arity(0)?;
                Ok(DslType::Unit)
            }
            "Bool" => {
                arity(0)?;
                Ok(DslType::Bool)
            }
            "Integer" => {
                arity(0)?;
                Ok(DslType::Integer)
            }
            "String" => {
                arity(0)?;
                Ok(DslType::Text)
            }
            "Symbol" => {
                arity(0)?;
                Ok(DslType::Symbol)
            }
            "List" => {
                arity(1)?;
                Ok(DslType::List(Box::new(arguments[0].clone())))
            }
            "Transform" => {
                arity(2)?;
                Ok(DslType::Transform {
                    source: Box::new(arguments[0].clone()),
                    target: Box::new(arguments[1].clone()),
                })
            }
            "Constraint" => {
                arity(1)?;
                Ok(DslType::Constraint(Box::new(arguments[0].clone())))
            }
            "Policy" => {
                arity(1)?;
                Ok(DslType::Policy(Box::new(arguments[0].clone())))
            }
            "Realizer" => {
                arity(2)?;
                Ok(DslType::Realizer {
                    source: Box::new(arguments[0].clone()),
                    target: Box::new(arguments[1].clone()),
                })
            }
            "RealizationRequest" => {
                arity(2)?;
                Ok(DslType::RealizationRequest {
                    source: Box::new(arguments[0].clone()),
                    target: Box::new(arguments[1].clone()),
                })
            }
            _ if source.path.len() == 1 && arguments.is_empty() => Ok(DslType::Variable(name)),
            _ => self.resolve_domain_type(source, &name, &arguments),
        }
    }

    fn resolve_domain_type(
        &self,
        source: &TypeExpr,
        name: &str,
        arguments: &[DslType],
    ) -> Result<DslType, CompileDiagnostic> {
        if !arguments.is_empty() {
            return Err(CompileDiagnostic::new(
                "dsl.domain-type-arity",
                source.span,
                format!("package object sort `{name}` does not accept host type arguments"),
            ));
        }
        let Some((alias, local)) = source.path.split_first() else {
            return Err(CompileDiagnostic::new(
                "dsl.unknown-type",
                source.span,
                "empty type path",
            ));
        };
        let package = self.packages.get(alias).ok_or_else(|| {
            CompileDiagnostic::new(
                "dsl.unqualified-domain-type",
                source.span,
                format!("domain type `{name}` is not qualified by an imported package"),
            )
            .with_remediation("write `package_alias.ObjectSort` after an explicit `use`")
        })?;
        let contract = self
            .registry
            .package(&package.id)
            .expect("imported package remains in immutable snapshot");
        let local = local.join(".");
        let candidates = contract
            .vocabulary
            .object_sorts
            .iter()
            .filter(|sort| local_name(sort.key.as_str()).eq_ignore_ascii_case(&local))
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            return Err(CompileDiagnostic::new(
                "dsl.unknown-domain-type",
                source.span,
                format!(
                    "`{local}` is not an unambiguous object sort in `{}`",
                    package.id
                ),
            )
            .with_applicability(format!(
                "object sorts: {}",
                contract
                    .vocabulary
                    .object_sorts
                    .iter()
                    .map(|sort| sort.key.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
            .with_remediation("select one of the package's declared object sorts"));
        }
        Ok(DslType::Domain {
            package: format!("{}@{}", package.id, package.version),
            sort: candidates[0].key.as_str().to_owned(),
        })
    }

    fn compile_definition(
        &mut self,
        name: &str,
        params: &[ValueParam],
        value: &Expr,
        span: Span,
    ) -> Result<(String, CoreExpr), CompileDiagnostic> {
        let mut parameter_types = Vec::new();
        let mut shadowed = Vec::new();
        for parameter in params {
            let ty = parameter.annotation.as_ref().map_or_else(
                || Ok(DslType::Variable(parameter.name.clone())),
                |annotation| self.resolve_type(annotation),
            )?;
            parameter_types.push((parameter.name.clone(), ty.clone()));
            shadowed.push((
                parameter.name.clone(),
                self.bindings
                    .insert(parameter.name.clone(), Binding { ty, core: None }),
            ));
        }
        let body = self.compile_expr(value, span);
        for (parameter, previous) in shadowed {
            if let Some(previous) = previous {
                self.bindings.insert(parameter, previous);
            } else {
                self.bindings.remove(&parameter);
            }
        }
        let body = body?;
        let core = if parameter_types.is_empty() {
            body
        } else {
            let ty = DslType::Function {
                parameters: parameter_types.iter().map(|(_, ty)| ty.clone()).collect(),
                result: Box::new(body.ty.clone()),
            };
            self.node(
                span,
                ty,
                body.effects.clone(),
                CoreForm::Function {
                    parameters: parameter_types,
                    body: Box::new(body),
                },
                None,
            )
        };
        self.finish_binding(name, params.to_vec(), core, span)
    }

    fn finish_binding(
        &mut self,
        name: &str,
        _params: Vec<ValueParam>,
        core: CoreExpr,
        span: Span,
    ) -> Result<(String, CoreExpr), CompileDiagnostic> {
        if let Some(declared) = self.signatures.get(name)
            && !types_compatible(declared, &core.ty)
        {
            return Err(CompileDiagnostic::new(
                "dsl.signature-mismatch",
                span,
                format!(
                    "`{name}` is declared as `{declared}` but elaborates to `{}`",
                    core.ty
                ),
            )
            .with_expanded_core(core.canonical())
            .with_remediation(
                "correct the signature, constructor qualification, or transform composition",
            ));
        }
        if self.bindings.contains_key(name) {
            return Err(CompileDiagnostic::new(
                "dsl.duplicate-definition",
                span,
                format!("`{name}` is defined more than once"),
            ));
        }
        self.bindings.insert(
            name.to_owned(),
            Binding {
                ty: core.ty.clone(),
                core: Some(core.clone()),
            },
        );
        Ok((name.to_owned(), core))
    }

    fn compile_expr(
        &mut self,
        source: &Expr,
        fallback: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let span = source.span().unwrap_or(fallback);
        match source {
            Expr::Number {
                value,
                is_float,
                unit,
            } if !*is_float && unit.is_empty() => Ok(self.literal(
                span,
                DslType::Integer,
                PackageValue::Integer(*value as i64),
            )),
            Expr::StringLit { value } | Expr::MiniString { source: value } => Ok(self.literal(
                span,
                DslType::Text,
                PackageValue::Text(value.clone()),
            )),
            Expr::Symbol { name } => Ok(self.literal(
                span,
                DslType::Symbol,
                PackageValue::Text(name.clone()),
            )),
            Expr::Identifier { name, .. } => {
                self.compile_reference(std::slice::from_ref(name), span)
            }
            Expr::QualifiedIdent { parts, .. } => self.compile_reference(parts, span),
            Expr::Call {
                func,
                args,
                kwargs,
                ..
            } => {
                if func == "focus" {
                    return self.compile_focus(args, kwargs, span);
                }
                if func == "context" {
                    return self.compile_context(args, kwargs, span);
                }
                if func == "realize" {
                    return self.compile_realize(args, kwargs, span);
                }
                let arguments = args
                    .iter()
                    .map(|argument| self.compile_expr(argument, span))
                    .collect::<Result<Vec<_>, _>>()?;
                let parameters = kwargs
                    .iter()
                    .map(|argument| {
                        self.compile_expr(&argument.value, span)
                            .map(|value| (argument.key.clone(), value))
                    })
                    .collect::<Result<BTreeMap<_, _>, _>>()?;
                let path = func.split('.').map(str::to_owned).collect::<Vec<_>>();
                if path.len() > 1 || self.exposed.contains_key(func) {
                    self.compile_component(&path, arguments, parameters, span)
                } else {
                    self.compile_local_call(func, arguments, &parameters, span)
                }
            }
            Expr::Pipe { left, right, .. } => {
                let value = self.compile_expr(left, span)?;
                let transform = self.compile_expr(right, span)?;
                self.apply_transform(value, transform, span)
            }
            Expr::Compose { left, right } => {
                let first = self.compile_expr(left, span)?;
                let second = self.compile_expr(right, span)?;
                self.compose(first, second, span)
            }
            Expr::Stack { left, right } => {
                let left = self.compile_expr(left, span)?;
                let right = self.compile_expr(right, span)?;
                self.parallel(left, right, span)
            }
            Expr::ListExpr { items } => {
                let items = items
                    .iter()
                    .map(|item| self.compile_expr(item, span))
                    .collect::<Result<Vec<_>, _>>()?;
                self.compile_list(items, span)
            }
            Expr::TupleExpr { items } => {
                let items = items
                    .iter()
                    .map(|item| self.compile_expr(item, span))
                    .collect::<Result<Vec<_>, _>>()?;
                let ty = DslType::Tuple(items.iter().map(|item| item.ty.clone()).collect());
                let value = package_values(&items).map(PackageValue::List);
                let effects = merged_effects(&items);
                Ok(self.node(span, ty, effects, CoreForm::List(items), value))
            }
            Expr::RecordExpr { name, fields, .. } => {
                let fields = fields
                    .iter()
                    .map(|field| {
                        self.compile_expr(&field.value, span)
                            .map(|value| (field.key.clone(), value))
                    })
                    .collect::<Result<BTreeMap<_, _>, _>>()?;
                if name.is_empty() {
                    Ok(self.compile_record(fields, span))
                } else if self.resolve_component(name, span).is_ok() {
                    self.compile_component(name, Vec::new(), fields, span)
                } else {
                    Ok(self.compile_record(fields, span))
                }
            }
            _ => Err(CompileDiagnostic::new(
                "dsl.expression-not-structural",
                span,
                "this expression has no package-neutral structural elaboration",
            )
            .with_remediation(
                "use literals, records, lists, package components, typed transforms, focus, context, or realize",
            )),
        }
    }

    fn compile_reference(
        &mut self,
        path: &[String],
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        if path.len() == 1
            && let Some(binding) = self.bindings.get(&path[0])
        {
            return Ok(self.node(
                span,
                binding.ty.clone(),
                BTreeSet::new(),
                CoreForm::Reference(path[0].clone()),
                binding.core.as_ref().and_then(|core| core.value.clone()),
            ));
        }
        let component = self.resolve_component(path, span)?;
        let (ty, effects) = component_type(&component);
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Component {
                identity: component.identity,
                arguments: Vec::new(),
                parameters: BTreeMap::new(),
            },
            None,
        ))
    }

    fn compile_component(
        &mut self,
        path: &[String],
        arguments: Vec<CoreExpr>,
        parameters: BTreeMap<String, CoreExpr>,
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let component = self.resolve_component(path, span)?;
        let (declared_type, mut effects) = component_type(&component);
        effects.extend(merged_effects(&arguments));
        effects.extend(merged_effects(parameters.values()));

        let mut parameter_values = BTreeMap::new();
        for (name, value) in &parameters {
            let key = StableKey::new(name.clone()).map_err(|error| {
                CompileDiagnostic::new(
                    "dsl.invalid-parameter-name",
                    value.span,
                    format!("`{name}` cannot be a package parameter key: {error}"),
                )
            })?;
            let package_value = value.value.clone().ok_or_else(|| {
                CompileDiagnostic::new(
                    "dsl.non-structural-parameter",
                    value.span,
                    format!(
                        "parameter `{name}` of `{}` is not a compile-time structural value",
                        component.identity
                    ),
                )
                .with_applicability(component.contract.applicability.clone())
                .with_remediation(component.contract.remediation.clone())
            })?;
            parameter_values.insert(key, package_value);
        }

        let value = if matches!(
            component.contract.kind,
            ComponentKind::Constructor | ComponentKind::Notation
        ) {
            let input = if arguments.is_empty() {
                PackageValue::Unit
            } else {
                let values = package_values(&arguments).ok_or_else(|| {
                    CompileDiagnostic::new(
                        "dsl.non-structural-input",
                        span,
                        format!(
                            "input to `{}` is not a compile-time structural value",
                            component.identity
                        ),
                    )
                    .with_applicability(component.contract.applicability.clone())
                    .with_remediation(component.contract.remediation.clone())
                })?;
                if values.len() == 1 {
                    values.into_iter().next().expect("one item")
                } else {
                    PackageValue::List(values)
                }
            };
            let request = ComponentRequest::new(input).with_parameters(parameter_values);
            match self.registry.invoke(&component.key, &request) {
                Ok(value) => Some(value),
                Err(error) => {
                    let expanded =
                        format!(
                            "{}({})",
                            component.identity,
                            arguments
                                .iter()
                                .map(CoreExpr::canonical)
                                .chain(parameters.iter().map(|(name, value)| {
                                    format!("{name}={}", value.canonical())
                                }))
                                .collect::<Vec<_>>()
                                .join(",")
                        );
                    return Err(Self::domain_error(
                        "dsl.package-constructor-rejected",
                        span,
                        &component,
                        &error.to_string(),
                    )
                    .with_expanded_core(expanded));
                }
            }
        } else {
            None
        };

        let form = CoreForm::Component {
            identity: component.identity.clone(),
            arguments,
            parameters,
        };
        let core = self.node(span, declared_type, effects, form, value);
        self.maybe_lint_low_level(&component, &core);
        Ok(core)
    }

    fn compile_list(
        &mut self,
        items: Vec<CoreExpr>,
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let item_type = items
            .first()
            .map_or(DslType::Unknown, |item| item.ty.clone());
        if let Some(conflict) = items
            .iter()
            .find(|item| !types_compatible(&item_type, &item.ty))
        {
            return Err(CompileDiagnostic::new(
                "dsl.heterogeneous-list",
                conflict.span,
                format!(
                    "list item has type `{}`, expected `{item_type}`",
                    conflict.ty
                ),
            )
            .with_remediation("use a tuple for heterogeneous values"));
        }
        let value = package_values(&items).map(PackageValue::List);
        let effects = merged_effects(&items);
        Ok(self.node(
            span,
            DslType::List(Box::new(item_type)),
            effects,
            CoreForm::List(items),
            value,
        ))
    }

    fn compile_record(&mut self, fields: BTreeMap<String, CoreExpr>, span: Span) -> CoreExpr {
        let ty = DslType::Record(
            fields
                .iter()
                .map(|(name, value)| (name.clone(), value.ty.clone()))
                .collect(),
        );
        let effects = merged_effects(fields.values());
        let value = fields
            .iter()
            .map(|(name, value)| Some((StableKey::new(name.clone()).ok()?, value.value.clone()?)))
            .collect::<Option<BTreeMap<_, _>>>()
            .map(PackageValue::Record);
        self.node(span, ty, effects, CoreForm::Record(fields), value)
    }

    fn compile_local_call(
        &mut self,
        function: &str,
        arguments: Vec<CoreExpr>,
        parameters: &BTreeMap<String, CoreExpr>,
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        if !parameters.is_empty() {
            return Err(CompileDiagnostic::new(
                "dsl.local-call-named-arguments",
                span,
                format!("generic local function `{function}` has no declared named parameters"),
            ));
        }
        let binding = self.bindings.get(function).ok_or_else(|| {
            CompileDiagnostic::new(
                "dsl.unknown-name",
                span,
                format!("`{function}` is neither a local definition nor an imported component"),
            )
            .with_remediation(
                "define the name, expose it explicitly, or qualify it with a package alias",
            )
        })?;
        let DslType::Function { parameters, result } = &binding.ty else {
            return Err(CompileDiagnostic::new(
                "dsl.not-callable",
                span,
                format!("`{function}` has type `{}` and is not callable", binding.ty),
            ));
        };
        if parameters.len() != arguments.len() {
            return Err(CompileDiagnostic::new(
                "dsl.call-arity",
                span,
                format!(
                    "`{function}` expects {} arguments, found {}",
                    parameters.len(),
                    arguments.len()
                ),
            ));
        }
        let mut substitutions = BTreeMap::new();
        for (expected, actual) in parameters.iter().zip(&arguments) {
            unify(expected, &actual.ty, &mut substitutions).map_err(|detail| {
                CompileDiagnostic::new(
                    "dsl.call-type-mismatch",
                    actual.span,
                    format!("argument to `{function}` is ill-typed: {detail}"),
                )
            })?;
        }
        let result = substitute(result, &substitutions);
        let effects = merged_effects(&arguments);
        Ok(self.node(
            span,
            result,
            effects,
            CoreForm::Call {
                function: function.to_owned(),
                arguments,
            },
            None,
        ))
    }

    fn apply_transform(
        &mut self,
        value: CoreExpr,
        transform: CoreExpr,
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let DslType::Transform { source, target } = &transform.ty else {
            return Err(CompileDiagnostic::new(
                "dsl.expected-transform",
                transform.span,
                format!(
                    "right side of `|>` has type `{}`, not a transform",
                    transform.ty
                ),
            )
            .with_expanded_core(transform.canonical())
            .with_remediation(
                "select or construct a package component of kind `typed_transform`",
            ));
        };
        if !types_compatible(source, &value.ty) {
            let diagnostic = CompileDiagnostic::new(
                "dsl.transform-source-mismatch",
                span,
                format!(
                    "transform accepts `{source}` but pipeline supplies `{}`",
                    value.ty
                ),
            )
            .with_expanded_core(transform.canonical());
            return Err(self.guide_core_diagnostic(diagnostic, &transform));
        }
        let ty = (**target).clone();
        let mut effects = value.effects.clone();
        effects.extend(transform.effects.clone());
        // Fully structural deterministic/partial transforms may run at
        // elaboration so later package constructors can consume their typed
        // output. Relational, optimizing, stochastic, interactive, and
        // continuous transforms remain requests for their proper handlers.
        let structural_value = match (&value.value, &transform.form) {
            (
                Some(input),
                CoreForm::Component {
                    identity,
                    arguments,
                    parameters,
                },
            ) if arguments.is_empty()
                && transform.effects.iter().all(|effect| {
                    matches!(
                        effect,
                        EffectClass::Pure | EffectClass::Partial | EffectClass::Capability(_)
                    )
                }) =>
            {
                let parameter_values = parameters
                    .iter()
                    .map(|(name, expression)| {
                        let key = StableKey::new(name.clone()).map_err(|error| {
                            CompileDiagnostic::new(
                                "dsl.invalid-parameter-name",
                                expression.span,
                                format!("`{name}` cannot be a package parameter key: {error}"),
                            )
                        })?;
                        let value = expression.value.clone().ok_or_else(|| {
                            let diagnostic = CompileDiagnostic::new(
                                "dsl.non-structural-parameter",
                                expression.span,
                                format!(
                                    "parameter `{name}` of `{identity}` is not a compile-time structural value"
                                ),
                            );
                            self.guide_identity_diagnostic(diagnostic, identity)
                        })?;
                        Ok((key, value))
                    })
                    .collect::<Result<BTreeMap<_, _>, CompileDiagnostic>>()?;
                let key = StableKey::new(identity.component.clone()).map_err(|error| {
                    CompileDiagnostic::new(
                        "dsl.invalid-component-identity",
                        transform.span,
                        format!("package component identity is invalid: {error}"),
                    )
                })?;
                let request =
                    ComponentRequest::new(input.clone()).with_parameters(parameter_values);
                Some(self.registry.invoke(&key, &request).map_err(|error| {
                    let diagnostic = CompileDiagnostic::new(
                        "dsl.package-transform-rejected",
                        span,
                        format!("typed transform `{identity}` rejected its input: {error}"),
                    )
                    .with_expanded_core(transform.canonical());
                    self.guide_identity_diagnostic(diagnostic, identity)
                })?)
            }
            _ => None,
        };
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Apply {
                value: Box::new(value),
                transform: Box::new(transform),
            },
            structural_value,
        ))
    }

    fn compose(
        &mut self,
        first: CoreExpr,
        second: CoreExpr,
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let DslType::Transform {
            source: first_source,
            target: first_target,
        } = &first.ty
        else {
            return Err(expected_transform(first.span, "left side of `>>`", &first));
        };
        let DslType::Transform {
            source: second_source,
            target: second_target,
        } = &second.ty
        else {
            return Err(expected_transform(
                second.span,
                "right side of `>>`",
                &second,
            ));
        };
        if !types_compatible(first_target, second_source) {
            return Err(CompileDiagnostic::new(
                "dsl.transform-composition-mismatch",
                span,
                format!(
                    "first transform produces `{first_target}` but second accepts `{second_source}`"
                ),
            )
            .with_expanded_core(format!("{} >> {}", first.canonical(), second.canonical()))
            .with_remediation("insert an explicit package bridge transform between these sorts"));
        }
        let ty = DslType::Transform {
            source: first_source.clone(),
            target: second_target.clone(),
        };
        let mut effects = first.effects.clone();
        effects.extend(second.effects.clone());
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Sequential {
                first: Box::new(first),
                second: Box::new(second),
            },
            None,
        ))
    }

    fn parallel(
        &mut self,
        left: CoreExpr,
        right: CoreExpr,
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let DslType::Transform {
            source: left_source,
            target: left_target,
        } = &left.ty
        else {
            return Err(expected_transform(left.span, "left side of `||`", &left));
        };
        let DslType::Transform {
            source: right_source,
            target: right_target,
        } = &right.ty
        else {
            return Err(expected_transform(right.span, "right side of `||`", &right));
        };
        let ty = DslType::Transform {
            source: Box::new(DslType::Tuple(vec![
                (**left_source).clone(),
                (**right_source).clone(),
            ])),
            target: Box::new(DslType::Tuple(vec![
                (**left_target).clone(),
                (**right_target).clone(),
            ])),
        };
        let mut effects = left.effects.clone();
        effects.extend(right.effects.clone());
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Parallel {
                left: Box::new(left),
                right: Box::new(right),
            },
            None,
        ))
    }

    fn compile_focus(
        &mut self,
        args: &[Expr],
        kwargs: &[crate::ast::KwArg],
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let (focus_source, transform_source) = match args {
            [transform] => (
                keyword(kwargs, "name")
                    .or_else(|| keyword(kwargs, "path"))
                    .ok_or_else(|| {
                        CompileDiagnostic::new(
                            "dsl.focus-name-required",
                            span,
                            "`focus` requires `name=:focus_name`",
                        )
                    })?,
                transform,
            ),
            [focus, transform] => (focus, transform),
            _ => {
                return Err(CompileDiagnostic::new(
                    "dsl.focus-arity",
                    span,
                    "`focus` expects `focus(name, transform)` or `focus(transform, name=:name)`",
                ));
            }
        };
        let focus_text = source_scalar(focus_source).ok_or_else(|| {
            CompileDiagnostic::new(
                "dsl.focus-name-literal",
                focus_source.span().unwrap_or(span),
                "focus name must be a symbol or string literal",
            )
        })?;
        let name = FocusName::new(focus_text.clone()).map_err(|error| {
            CompileDiagnostic::new(
                "dsl.invalid-focus-name",
                focus_source.span().unwrap_or(span),
                format!("invalid focus name `{focus_text}`: {error}"),
            )
        })?;
        let transform = self.compile_expr(transform_source, span)?;
        if !matches!(transform.ty, DslType::Transform { .. }) {
            return Err(expected_transform(
                transform.span,
                "focused expression",
                &transform,
            ));
        }
        let model = if let Some(model) = keyword(kwargs, "model") {
            source_scalar(model).ok_or_else(|| {
                CompileDiagnostic::new(
                    "dsl.focus-model-literal",
                    model.span().unwrap_or(span),
                    "focus model must be a stable string or symbol",
                )
            })?
        } else {
            first_model(&transform).ok_or_else(|| {
                CompileDiagnostic::new(
                    "dsl.focus-model-required",
                    span,
                    "the focused transform does not select a unique certified model",
                )
                .with_remediation("pass `model='package.model@revision'` explicitly")
            })?
        };
        StableKey::new(model.clone()).map_err(|error| {
            CompileDiagnostic::new(
                "dsl.invalid-focus-model",
                span,
                format!("focus model `{model}` is not a stable model key: {error}"),
            )
        })?;
        let ty = transform.ty.clone();
        let effects = transform.effects.clone();
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Focus {
                name,
                model,
                transform: Box::new(transform),
            },
            None,
        ))
    }

    fn compile_context(
        &mut self,
        args: &[Expr],
        kwargs: &[crate::ast::KwArg],
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let [value_source] = args else {
            return Err(CompileDiagnostic::new(
                "dsl.context-arity",
                span,
                "`context` expects exactly one positional expression",
            ));
        };
        let value = self.compile_expr(value_source, span)?;
        let theory = keyword(kwargs, "theory")
            .map(|source| {
                source_scalar(source).ok_or_else(|| {
                    CompileDiagnostic::new(
                        "dsl.context-theory-literal",
                        source.span().unwrap_or(span),
                        "theory selection must be a string or symbol",
                    )
                })
            })
            .transpose()?;
        let model = keyword(kwargs, "model")
            .map(|source| {
                source_scalar(source).ok_or_else(|| {
                    CompileDiagnostic::new(
                        "dsl.context-model-literal",
                        source.span().unwrap_or(span),
                        "model selection must be a string or symbol",
                    )
                })
            })
            .transpose()?;
        let (available_theories, available_models) = component_contexts(&value);
        if let Some(theory) = &theory
            && !available_theories.iter().any(|item| item == theory)
        {
            return Err(CompileDiagnostic::new(
                "dsl.context-theory-not-applicable",
                span,
                format!("theory `{theory}` is not provided by the expression's packages"),
            )
            .with_applicability(format!(
                "available theories: {}",
                available_theories.join(", ")
            ))
            .with_remediation("select one of the expanded theory identities"));
        }
        if let Some(model) = &model
            && !available_models.iter().any(|item| item == model)
        {
            return Err(CompileDiagnostic::new(
                "dsl.context-model-not-applicable",
                span,
                format!("model `{model}` is not provided by the expression's packages"),
            )
            .with_applicability(format!("available models: {}", available_models.join(", ")))
            .with_remediation("select one of the expanded model identities"));
        }
        let ty = value.ty.clone();
        let effects = value.effects.clone();
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Context {
                theory,
                model,
                value: Box::new(value),
            },
            None,
        ))
    }

    fn compile_realize(
        &mut self,
        args: &[Expr],
        kwargs: &[crate::ast::KwArg],
        span: Span,
    ) -> Result<CoreExpr, CompileDiagnostic> {
        let value_source = args.first().ok_or_else(|| {
            CompileDiagnostic::new(
                "dsl.realize-value-required",
                span,
                "`realize` requires a domain value",
            )
        })?;
        let realizer_source = args
            .get(1)
            .or_else(|| keyword(kwargs, "with"))
            .or_else(|| keyword(kwargs, "realizer"))
            .ok_or_else(|| {
                CompileDiagnostic::new(
                    "dsl.realizer-required",
                    span,
                    "`realize` requires an explicit package realizer",
                )
                .with_remediation("pass `with=package_alias.realizer(...)`")
            })?;
        let value = self.compile_expr(value_source, span)?;
        let realizer = self.compile_expr(realizer_source, span)?;
        let DslType::Realizer { source, target } = &realizer.ty else {
            let diagnostic = CompileDiagnostic::new(
                "dsl.expected-realizer",
                realizer.span,
                format!("selected realization component has type `{}`", realizer.ty),
            )
            .with_expanded_core(realizer.canonical());
            return Err(self.guide_core_diagnostic(diagnostic, &realizer));
        };
        if !types_compatible(source, &value.ty) {
            let diagnostic = CompileDiagnostic::new(
                "dsl.realizer-source-mismatch",
                span,
                format!(
                    "realizer accepts `{source}` but value has type `{}`",
                    value.ty
                ),
            )
            .with_expanded_core(realizer.canonical());
            return Err(self.guide_core_diagnostic(diagnostic, &realizer));
        }

        let policy = keyword(kwargs, "policy")
            .map(|source| self.compile_expr(source, span))
            .transpose()?
            .map(Box::new);
        if let Some(policy) = &policy {
            let DslType::Policy(policy_source) = &policy.ty else {
                let diagnostic = CompileDiagnostic::new(
                    "dsl.expected-policy",
                    policy.span,
                    format!("realization policy has type `{}`", policy.ty),
                );
                return Err(self.guide_core_diagnostic(diagnostic, policy));
            };
            if !types_compatible(policy_source, &value.ty) {
                let diagnostic = CompileDiagnostic::new(
                    "dsl.policy-source-mismatch",
                    policy.span,
                    format!(
                        "policy applies to `{policy_source}`, not the value type `{}`",
                        value.ty
                    ),
                );
                return Err(self.guide_core_diagnostic(diagnostic, policy));
            }
        }

        let constraints = keyword(kwargs, "constraints")
            .map(|source| self.compile_expr(source, span))
            .transpose()?
            .map_or_else(Vec::new, |core| match core.form {
                CoreForm::List(items) => items,
                _ => vec![core],
            });
        for constraint in &constraints {
            let DslType::Constraint(constraint_source) = &constraint.ty else {
                let diagnostic = CompileDiagnostic::new(
                    "dsl.expected-constraint",
                    constraint.span,
                    format!("realization constraint has type `{}`", constraint.ty),
                );
                return Err(self.guide_core_diagnostic(diagnostic, constraint));
            };
            if !types_compatible(constraint_source, &value.ty) {
                let diagnostic = CompileDiagnostic::new(
                    "dsl.constraint-source-mismatch",
                    constraint.span,
                    format!(
                        "constraint applies to `{constraint_source}`, not `{}`",
                        value.ty
                    ),
                );
                return Err(self.guide_core_diagnostic(diagnostic, constraint));
            }
        }

        let seed = keyword(kwargs, "seed")
            .map(|source| self.compile_expr(source, span))
            .transpose()?
            .map_or(Ok(0_u64), |core| match core.value {
                Some(PackageValue::Integer(seed)) if seed >= 0 => Ok(seed as u64),
                _ => Err(CompileDiagnostic::new(
                    "dsl.seed-integer-required",
                    core.span,
                    "realization seed must be a non-negative integer",
                )),
            })?;
        let ty = DslType::RealizationRequest {
            source: Box::new(value.ty.clone()),
            target: target.clone(),
        };
        let mut effects = value.effects.clone();
        effects.extend(realizer.effects.clone());
        if let Some(policy) = &policy {
            effects.extend(policy.effects.clone());
        }
        effects.extend(merged_effects(&constraints));
        Ok(self.node(
            span,
            ty,
            effects,
            CoreForm::Realize {
                value: Box::new(value),
                realizer: Box::new(realizer),
                policy,
                constraints,
                seed,
            },
            None,
        ))
    }

    fn resolve_component(
        &self,
        path: &[String],
        span: Span,
    ) -> Result<ResolvedComponent, CompileDiagnostic> {
        if path.len() == 1 {
            return self.exposed.get(&path[0]).cloned().ok_or_else(|| {
                CompileDiagnostic::new(
                    "dsl.unqualified-component",
                    span,
                    format!("component `{}` was not explicitly exposed", path[0]),
                )
                .with_remediation(
                    "qualify it as `package_alias.component` or add it to `exposing [...]`",
                )
            });
        }
        let alias = &path[0];
        let local = path[1..].join(".");
        let package = self.packages.get(alias).ok_or_else(|| {
            CompileDiagnostic::new(
                "dsl.unknown-package-alias",
                span,
                format!("`{alias}` is not an imported package alias"),
            )
            .with_remediation("add an explicit `use package.id as alias` declaration")
        })?;
        let contract = self
            .registry
            .package(&package.id)
            .expect("imported package remains in immutable snapshot");
        let component = resolve_in_contract(contract, &local).map_err(|candidates| {
            CompileDiagnostic::new(
                "dsl.unknown-package-component",
                span,
                format!(
                    "`{local}` is not an unambiguous component of `{}`",
                    package.id
                ),
            )
            .with_applicability(format!("package vocabulary: {}", candidates.join(", ")))
            .with_remediation("select a listed qualified component")
        })?;
        Ok(resolved_component(contract, component))
    }

    fn domain_error(
        code: &str,
        span: Span,
        component: &ResolvedComponent,
        message: &str,
    ) -> CompileDiagnostic {
        CompileDiagnostic::new(
            code,
            span,
            format!("{} rejected the expression: {message}", component.identity),
        )
        .with_applicability(component.contract.applicability.clone())
        .with_remediation(component.contract.remediation.clone())
    }

    fn guide_core_diagnostic(
        &self,
        diagnostic: CompileDiagnostic,
        core: &CoreExpr,
    ) -> CompileDiagnostic {
        match component_identity(core) {
            Some(identity) => self.guide_identity_diagnostic(diagnostic, identity),
            None => diagnostic,
        }
    }

    fn guide_identity_diagnostic(
        &self,
        diagnostic: CompileDiagnostic,
        identity: &QualifiedComponent,
    ) -> CompileDiagnostic {
        let key = StableKey::new(identity.component.clone())
            .expect("expanded registered component identity remains a stable key");
        let contract = &self
            .registry
            .component(&key)
            .expect("expanded component remains in the immutable registry")
            .contract;
        diagnostic
            .with_applicability(contract.applicability.clone())
            .with_remediation(contract.remediation.clone())
    }

    fn maybe_lint_low_level(&mut self, component: &ResolvedComponent, core: &CoreExpr) {
        if component.contract.kind != ComponentKind::Constructor {
            return;
        }
        let Some(output) = &component.contract.output_sort else {
            return;
        };
        let package = PackageId::new(component.identity.package.clone())
            .expect("registered package id remains valid");
        let contract = self
            .registry
            .package(&package)
            .expect("component owner remains registered");
        let notation = contract.notation.iter().find(|notation| {
            notation.output_sort.as_ref() == Some(output)
                && notation.input_sort.as_ref().is_some_and(|input| {
                    local_name(input.as_str()).contains("text")
                        || local_name(input.as_str()).contains("string")
                })
        });
        if let Some(notation) = notation {
            self.lints.push(CompileLint {
                code: "dsl.prefer-package-notation".to_owned(),
                span: core.span,
                message: format!(
                    "the low-level constructor `{}` has a package-declared notation abstraction",
                    component.identity
                ),
                abstraction: resolved_component(contract, notation).identity,
            });
        }
    }

    fn literal(&mut self, span: Span, ty: DslType, value: PackageValue) -> CoreExpr {
        self.node(
            span,
            ty,
            BTreeSet::new(),
            CoreForm::Literal(value.clone()),
            Some(value),
        )
    }

    fn node(
        &mut self,
        span: Span,
        ty: DslType,
        effects: BTreeSet<EffectClass>,
        form: CoreForm,
        value: Option<PackageValue>,
    ) -> CoreExpr {
        let mut core = CoreExpr {
            id: String::new(),
            span,
            ty,
            effects,
            form,
            value,
        };
        core.id = stable_core_id(&core.canonical());
        self.identities.push(SourceCoreIdentity {
            source: span,
            core_id: core.id.clone(),
        });
        core
    }
}

impl CompileDiagnostic {
    fn new(code: impl Into<String>, primary: Span, message: impl Into<String>) -> Self {
        Self {
            code: code.into().into_boxed_str(),
            primary,
            message: message.into().into_boxed_str(),
            applicability: None,
            remediation: None,
            expanded_core: None,
        }
    }

    fn with_applicability(mut self, applicability: impl Into<String>) -> Self {
        self.applicability = Some(applicability.into().into_boxed_str());
        self
    }

    fn with_remediation(mut self, remediation: impl Into<String>) -> Self {
        self.remediation = Some(remediation.into().into_boxed_str());
        self
    }

    fn with_expanded_core(mut self, expanded_core: impl Into<String>) -> Self {
        self.expanded_core = Some(expanded_core.into().into_boxed_str());
        self
    }
}

impl CoreExpr {
    /// Canonical expansion of this expression.
    #[must_use]
    pub fn canonical(&self) -> String {
        let body = match &self.form {
            CoreForm::Literal(value) => canonical_value(value),
            CoreForm::Reference(name) => format!("local::{name}"),
            CoreForm::Component {
                identity,
                arguments,
                parameters,
            } => {
                let mut entries = arguments
                    .iter()
                    .map(CoreExpr::canonical)
                    .collect::<Vec<_>>();
                entries.extend(
                    parameters
                        .iter()
                        .map(|(name, value)| format!("{name}={}", value.canonical())),
                );
                let context = format!(
                    " theories=[{}] models=[{}]",
                    identity.theories.join(","),
                    identity.models.join(",")
                );
                format!("{identity}({}){context}", entries.join(","))
            }
            CoreForm::List(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(CoreExpr::canonical)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            CoreForm::Record(fields) => format!(
                "{{{}}}",
                fields
                    .iter()
                    .map(|(name, value)| format!("{name}={}", value.canonical()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            CoreForm::Apply { value, transform } => {
                format!("apply({}, {})", value.canonical(), transform.canonical())
            }
            CoreForm::Sequential { first, second } => {
                format!("sequential({}, {})", first.canonical(), second.canonical())
            }
            CoreForm::Parallel { left, right } => {
                format!("parallel({}, {})", left.canonical(), right.canonical())
            }
            CoreForm::Focus {
                name,
                model,
                transform,
            } => format!(
                "focus(model={model},name={},transform={})",
                name.as_str(),
                transform.canonical()
            ),
            CoreForm::Context {
                theory,
                model,
                value,
            } => format!(
                "context(theory={},model={},value={})",
                theory.as_deref().unwrap_or("_"),
                model.as_deref().unwrap_or("_"),
                value.canonical()
            ),
            CoreForm::Realize {
                value,
                realizer,
                policy,
                constraints,
                seed,
            } => format!(
                "realize(value={},realizer={},policy={},constraints=[{}],seed={seed})",
                value.canonical(),
                realizer.canonical(),
                policy
                    .as_deref()
                    .map_or_else(|| "_".to_owned(), CoreExpr::canonical),
                constraints
                    .iter()
                    .map(CoreExpr::canonical)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            CoreForm::Function { parameters, body } => format!(
                "fn({})={}",
                parameters
                    .iter()
                    .map(|(name, ty)| format!("{name}:{ty}"))
                    .collect::<Vec<_>>()
                    .join(","),
                body.canonical()
            ),
            CoreForm::Call {
                function,
                arguments,
            } => format!(
                "call(local::{function},[{}])",
                arguments
                    .iter()
                    .map(CoreExpr::canonical)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        };
        let effects = self
            .effects
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        format!("{body} ![{effects}]")
    }
}

/// Elaborate a parsed program against a validated package registry.
pub fn elaborate(
    program: &Program,
    registry: &RegistrySnapshot,
) -> Result<ExpandedProgram, Vec<CompileDiagnostic>> {
    Compiler::new(registry).elaborate(program)
}

/// Parse and elaborate source in one control-side operation.
pub fn compile(
    source: &str,
    registry: &RegistrySnapshot,
) -> Result<ExpandedProgram, Vec<CompileDiagnostic>> {
    let program = crate::parse(source).map_err(|error| {
        vec![CompileDiagnostic::new(
            "dsl.parse",
            match &error {
                crate::WalkError::SyntaxError { byte, .. } => Span::new(
                    u32::try_from(*byte).unwrap_or(u32::MAX),
                    u32::try_from(byte.saturating_add(1)).unwrap_or(u32::MAX),
                ),
                _ => Span::default(),
            },
            error.to_string(),
        )]
    })?;
    elaborate(&program, registry)
}

/// Executable `expand`: parse, resolve, check, and emit stable qualified core.
///
/// ```
/// use neume_dsl::expand;
/// use neume_package::{PackageRegistry, RegistryId};
///
/// let registry = PackageRegistry::new(RegistryId::new("example.dsl")?);
/// let snapshot = registry.snapshot();
/// let core = expand("id(x: T) = x\nanswer = id(7)\n", &snapshot)
///     .expect("the generic program is structurally well typed");
/// assert!(core.contains("def answer : Integer"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn expand(source: &str, registry: &RegistrySnapshot) -> Result<String, Vec<CompileDiagnostic>> {
    compile(source, registry).map(|program| program.annotated())
}

fn resolved_component(
    package: &PackageContract,
    contract: &ComponentContract,
) -> ResolvedComponent {
    ResolvedComponent {
        identity: QualifiedComponent {
            package: package.id.as_str().to_owned(),
            version: package.version,
            component: contract.key.as_str().to_owned(),
            theories: package
                .theory_dependencies
                .iter()
                .map(|dependency| format!("{}@{}", dependency.theory, dependency.provider.version))
                .collect(),
            models: package
                .model_dependencies
                .iter()
                .map(|dependency| format!("{}@{}", dependency.model, dependency.provider.version))
                .collect(),
            kind: contract.kind,
            summary: contract.summary.clone(),
        },
        contract: contract.clone(),
        key: contract.key.clone(),
    }
}

fn resolve_in_contract<'a>(
    package: &'a PackageContract,
    requested: &str,
) -> Result<&'a ComponentContract, Vec<String>> {
    let exact = package
        .components()
        .filter(|component| component.key.as_str() == requested)
        .collect::<Vec<_>>();
    if exact.len() == 1 {
        return Ok(exact[0]);
    }
    let local = package
        .components()
        .filter(|component| local_name(component.key.as_str()) == requested)
        .collect::<Vec<_>>();
    if local.len() == 1 {
        return Ok(local[0]);
    }
    Err(package
        .components()
        .map(|component| component.key.as_str().to_owned())
        .collect())
}

fn local_name(key: &str) -> &str {
    key.rsplit(['.', '/', ':']).next().unwrap_or(key)
}

fn sort_type(component: &ResolvedComponent, sort: Option<&StableKey>) -> DslType {
    sort.map_or(DslType::Unknown, |sort| DslType::Domain {
        package: format!(
            "{}@{}",
            component.identity.package, component.identity.version
        ),
        sort: sort.as_str().to_owned(),
    })
}

fn component_type(component: &ResolvedComponent) -> (DslType, BTreeSet<EffectClass>) {
    let input = sort_type(component, component.contract.input_sort.as_ref());
    let output = sort_type(component, component.contract.output_sort.as_ref());
    let ty = match component.contract.kind {
        ComponentKind::Constructor | ComponentKind::Notation => output,
        ComponentKind::TypedTransform => DslType::Transform {
            source: Box::new(input),
            target: Box::new(output),
        },
        ComponentKind::Constraint => DslType::Constraint(Box::new(input)),
        ComponentKind::Policy => DslType::Policy(Box::new(input)),
        ComponentKind::Realizer => DslType::Realizer {
            source: Box::new(input),
            target: Box::new(output),
        },
        ComponentKind::Analysis | ComponentKind::Diagnostic => DslType::Function {
            parameters: vec![input],
            result: Box::new(output),
        },
    };
    let mut effects = BTreeSet::new();
    if component.contract.kind == ComponentKind::TypedTransform {
        effects.insert(EffectClass::Pure);
    }
    for capability in component
        .contract
        .requires
        .iter()
        .chain(&component.contract.provides)
    {
        let key = capability.as_str();
        let effect = if key.contains("partial") {
            EffectClass::Partial
        } else if key.contains("relation") {
            EffectClass::Relational
        } else if key.contains("optimiz") {
            EffectClass::Optimizing
        } else if key.contains("random") || key.contains("stochastic") {
            EffectClass::Stochastic
        } else if key.contains("interactive") || key.contains("live") {
            EffectClass::Interactive
        } else if key.contains("continuous") {
            EffectClass::Continuous
        } else {
            EffectClass::Capability(key.to_owned())
        };
        effects.insert(effect);
    }
    (ty, effects)
}

fn package_values<'a>(values: impl IntoIterator<Item = &'a CoreExpr>) -> Option<Vec<PackageValue>> {
    values
        .into_iter()
        .map(|value| value.value.clone())
        .collect()
}

fn merged_effects<'a>(values: impl IntoIterator<Item = &'a CoreExpr>) -> BTreeSet<EffectClass> {
    values
        .into_iter()
        .flat_map(|value| value.effects.iter().cloned())
        .collect()
}

fn keyword<'a>(arguments: &'a [crate::ast::KwArg], name: &str) -> Option<&'a Expr> {
    arguments
        .iter()
        .find(|argument| argument.key == name)
        .map(|argument| &argument.value)
}

fn source_scalar(source: &Expr) -> Option<String> {
    match source {
        Expr::StringLit { value } | Expr::MiniString { source: value } => Some(value.clone()),
        Expr::Symbol { name } | Expr::Identifier { name, .. } => Some(name.clone()),
        Expr::QualifiedIdent { parts, .. } => Some(parts.join(".")),
        _ => None,
    }
}

fn types_compatible(expected: &DslType, actual: &DslType) -> bool {
    match (expected, actual) {
        (DslType::Unknown | DslType::Variable(_), _)
        | (_, DslType::Unknown | DslType::Variable(_)) => true,
        (DslType::List(left), DslType::List(right))
        | (DslType::Constraint(left), DslType::Constraint(right))
        | (DslType::Policy(left), DslType::Policy(right)) => types_compatible(left, right),
        (
            DslType::Transform {
                source: left_source,
                target: left_target,
            }
            | DslType::Realizer {
                source: left_source,
                target: left_target,
            }
            | DslType::RealizationRequest {
                source: left_source,
                target: left_target,
            },
            DslType::Transform {
                source: right_source,
                target: right_target,
            }
            | DslType::Realizer {
                source: right_source,
                target: right_target,
            }
            | DslType::RealizationRequest {
                source: right_source,
                target: right_target,
            },
        ) => {
            types_compatible(left_source, right_source)
                && types_compatible(left_target, right_target)
        }
        (DslType::Tuple(left), DslType::Tuple(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| types_compatible(left, right))
        }
        (DslType::Record(left), DslType::Record(right)) => {
            left.len() == right.len()
                && left.iter().all(|(name, left)| {
                    right
                        .get(name)
                        .is_some_and(|right| types_compatible(left, right))
                })
        }
        _ => expected == actual,
    }
}

fn unify(
    expected: &DslType,
    actual: &DslType,
    substitutions: &mut BTreeMap<String, DslType>,
) -> Result<(), String> {
    if let DslType::Variable(variable) = expected {
        if let Some(previous) = substitutions.get(variable) {
            if types_compatible(previous, actual) {
                return Ok(());
            }
            return Err(format!(
                "type variable `{variable}` was `{previous}` and cannot also be `{actual}`"
            ));
        }
        substitutions.insert(variable.clone(), actual.clone());
        return Ok(());
    }
    if types_compatible(expected, actual) {
        Ok(())
    } else {
        Err(format!("expected `{expected}`, found `{actual}`"))
    }
}

fn substitute(ty: &DslType, substitutions: &BTreeMap<String, DslType>) -> DslType {
    match ty {
        DslType::Variable(variable) => substitutions
            .get(variable)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        DslType::List(item) => DslType::List(Box::new(substitute(item, substitutions))),
        DslType::Tuple(items) => DslType::Tuple(
            items
                .iter()
                .map(|item| substitute(item, substitutions))
                .collect(),
        ),
        DslType::Transform { source, target } => DslType::Transform {
            source: Box::new(substitute(source, substitutions)),
            target: Box::new(substitute(target, substitutions)),
        },
        DslType::Constraint(source) => {
            DslType::Constraint(Box::new(substitute(source, substitutions)))
        }
        DslType::Policy(source) => DslType::Policy(Box::new(substitute(source, substitutions))),
        DslType::Realizer { source, target } => DslType::Realizer {
            source: Box::new(substitute(source, substitutions)),
            target: Box::new(substitute(target, substitutions)),
        },
        DslType::RealizationRequest { source, target } => DslType::RealizationRequest {
            source: Box::new(substitute(source, substitutions)),
            target: Box::new(substitute(target, substitutions)),
        },
        DslType::Function { parameters, result } => DslType::Function {
            parameters: parameters
                .iter()
                .map(|parameter| substitute(parameter, substitutions))
                .collect(),
            result: Box::new(substitute(result, substitutions)),
        },
        DslType::Record(fields) => DslType::Record(
            fields
                .iter()
                .map(|(name, value)| (name.clone(), substitute(value, substitutions)))
                .collect(),
        ),
        _ => ty.clone(),
    }
}

fn expected_transform(span: Span, position: &str, core: &CoreExpr) -> CompileDiagnostic {
    CompileDiagnostic::new(
        "dsl.expected-transform",
        span,
        format!("{position} has type `{}`, not a transform", core.ty),
    )
    .with_expanded_core(core.canonical())
    .with_remediation("select a package component of kind `typed_transform`")
}

fn canonical_value(value: &PackageValue) -> String {
    match value {
        PackageValue::Unit => "()".to_owned(),
        PackageValue::Bool(value) => value.to_string(),
        PackageValue::Integer(value) => value.to_string(),
        PackageValue::Text(value) => format!("{value:?}"),
        PackageValue::List(items) => format!(
            "[{}]",
            items
                .iter()
                .map(canonical_value)
                .collect::<Vec<_>>()
                .join(",")
        ),
        PackageValue::Record(fields) => format!(
            "{{{}}}",
            fields
                .iter()
                .map(|(name, value)| format!("{name}={}", canonical_value(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        PackageValue::Variant { tag, value } => {
            format!("{}({})", tag, canonical_value(value))
        }
    }
}

pub(crate) fn stable_core_id(canonical: &str) -> String {
    // FNV-1a is intentionally specified here rather than delegated to
    // `DefaultHasher`, whose output is not a stable interoperability contract.
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in canonical.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("core:{hash:016x}")
}

fn first_model(core: &CoreExpr) -> Option<String> {
    let (_, models) = component_contexts(core);
    if models.len() == 1 {
        Some(models[0].split('@').next().unwrap_or(&models[0]).to_owned())
    } else {
        None
    }
}

fn component_identity(core: &CoreExpr) -> Option<&QualifiedComponent> {
    match &core.form {
        CoreForm::Component { identity, .. } => Some(identity),
        CoreForm::Focus { transform, .. } => component_identity(transform),
        CoreForm::Context { value, .. } => component_identity(value),
        _ => None,
    }
}

fn component_contexts(core: &CoreExpr) -> (Vec<String>, Vec<String>) {
    let mut theories = BTreeSet::new();
    let mut models = BTreeSet::new();
    collect_contexts(core, &mut theories, &mut models);
    (theories.into_iter().collect(), models.into_iter().collect())
}

fn collect_contexts(
    core: &CoreExpr,
    theories: &mut BTreeSet<String>,
    models: &mut BTreeSet<String>,
) {
    match &core.form {
        CoreForm::Component {
            identity,
            arguments,
            parameters,
        } => {
            theories.extend(identity.theories.iter().cloned());
            models.extend(identity.models.iter().cloned());
            for argument in arguments {
                collect_contexts(argument, theories, models);
            }
            for parameter in parameters.values() {
                collect_contexts(parameter, theories, models);
            }
        }
        CoreForm::List(items) => {
            for item in items {
                collect_contexts(item, theories, models);
            }
        }
        CoreForm::Record(fields) => {
            for value in fields.values() {
                collect_contexts(value, theories, models);
            }
        }
        CoreForm::Apply { value, transform } => {
            collect_contexts(value, theories, models);
            collect_contexts(transform, theories, models);
        }
        CoreForm::Sequential { first, second } => {
            collect_contexts(first, theories, models);
            collect_contexts(second, theories, models);
        }
        CoreForm::Parallel { left, right } => {
            collect_contexts(left, theories, models);
            collect_contexts(right, theories, models);
        }
        CoreForm::Focus { transform, .. } => collect_contexts(transform, theories, models),
        CoreForm::Context { value, .. } => collect_contexts(value, theories, models),
        CoreForm::Realize {
            value,
            realizer,
            policy,
            constraints,
            ..
        } => {
            collect_contexts(value, theories, models);
            collect_contexts(realizer, theories, models);
            if let Some(policy) = policy {
                collect_contexts(policy, theories, models);
            }
            for constraint in constraints {
                collect_contexts(constraint, theories, models);
            }
        }
        CoreForm::Function { body, .. } => collect_contexts(body, theories, models),
        CoreForm::Call { arguments, .. } => {
            for argument in arguments {
                collect_contexts(argument, theories, models);
            }
        }
        CoreForm::Literal(_) | CoreForm::Reference(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neume_package::{
        ComponentError, ComponentImplementation, ModelDependency, ObjectSort, PackageDefinition,
        PackageDependency, PackageRegistry, RegistryId, TheoryDependency,
    };

    #[derive(Clone)]
    struct TestComponent {
        key: StableKey,
        reject: bool,
    }

    impl ComponentImplementation for TestComponent {
        fn key(&self) -> StableKey {
            self.key.clone()
        }

        fn invoke(&self, request: &ComponentRequest) -> Result<PackageValue, ComponentError> {
            let rejected_degree = request.parameters.get(&StableKey::new("degree").unwrap())
                == Some(&PackageValue::Integer(99));
            if self.reject && rejected_degree {
                return Err(ComponentError::new(
                    StableKey::new("test.rejected").unwrap(),
                    "degree 99 is outside this mode",
                ));
            }
            Ok(PackageValue::Variant {
                tag: StableKey::new("test.value").unwrap(),
                value: Box::new(PackageValue::Record(request.parameters.clone())),
            })
        }
    }

    fn key(value: &str) -> StableKey {
        StableKey::new(value).unwrap()
    }

    #[derive(Clone, Copy)]
    struct FixtureGuidance {
        applicability: &'static str,
        remediation: &'static str,
    }

    const DEFAULT_GUIDANCE: FixtureGuidance = FixtureGuidance {
        applicability: "Fixture chord values.",
        remediation: "Supply a structurally valid fixture chord.",
    };

    fn component(
        package: &str,
        local: &str,
        kind: ComponentKind,
        input: Option<&str>,
        output: Option<&str>,
        guidance: FixtureGuidance,
    ) -> ComponentContract {
        let mut component = ComponentContract::new(
            key(&format!("{package}.{local}")),
            kind,
            format!("{local} test component"),
            guidance.applicability,
            guidance.remediation,
        );
        if let Some(input) = input {
            component = component.with_input_sort(key(&format!("{package}.{input}")));
        }
        if let Some(output) = output {
            component = component.with_output_sort(key(&format!("{package}.{output}")));
        }
        component
    }

    fn install(
        registry: &mut PackageRegistry,
        id: &str,
        reject_constructor: bool,
        guidance: FixtureGuidance,
    ) -> RegistrySnapshot {
        let mut contract = PackageContract::new(
            PackageId::new(id).unwrap(),
            PackageVersion::new(2, 3, 4),
            format!("{id} test vocabulary"),
        );
        for sort in ["text", "chord", "event"] {
            contract.vocabulary.object_sorts.push(ObjectSort {
                key: key(&format!("{id}.{sort}")),
                description: format!("{sort} values"),
            });
        }
        contract.constructors.push(component(
            id,
            "chord",
            ComponentKind::Constructor,
            None,
            Some("chord"),
            guidance,
        ));
        contract.notation.push(component(
            id,
            "parse",
            ComponentKind::Notation,
            Some("text"),
            Some("chord"),
            guidance,
        ));
        contract.typed_transforms.push(
            component(
                id,
                "invert",
                ComponentKind::TypedTransform,
                Some("chord"),
                Some("chord"),
                guidance,
            )
            .providing(vec![key("effect.stochastic")]),
        );
        contract.typed_transforms.push(component(
            id,
            "emit",
            ComponentKind::TypedTransform,
            Some("event"),
            Some("event"),
            guidance,
        ));
        contract.constraints.push(component(
            id,
            "in_register",
            ComponentKind::Constraint,
            Some("chord"),
            None,
            guidance,
        ));
        contract.constraints.push(component(
            id,
            "event_only",
            ComponentKind::Constraint,
            Some("event"),
            None,
            guidance,
        ));
        contract.policies.push(component(
            id,
            "pick",
            ComponentKind::Policy,
            Some("chord"),
            None,
            guidance,
        ));
        contract.realizers.push(component(
            id,
            "render",
            ComponentKind::Realizer,
            Some("chord"),
            Some("event"),
            guidance,
        ));
        contract.diagnostics.push(component(
            id,
            "explain",
            ComponentKind::Diagnostic,
            Some("chord"),
            None,
            guidance,
        ));
        let components = contract
            .components()
            .map(|component| TestComponent {
                key: component.key.clone(),
                reject: reject_constructor && component.kind == ComponentKind::Constructor,
            })
            .collect::<Vec<_>>();
        let mut definition = PackageDefinition::new(contract);
        for component in components {
            definition = definition.with_component(component);
        }
        registry.register(definition).unwrap()
    }

    fn registry() -> RegistrySnapshot {
        let mut registry = PackageRegistry::new(RegistryId::new("test.dsl.registry").unwrap());
        install(&mut registry, "org.test.tonal", false, DEFAULT_GUIDANCE)
    }

    #[test]
    fn component_identity_expands_theory_and_model_dependencies() {
        let provider = PackageDependency {
            package: PackageId::new("org.test.model").unwrap(),
            version: PackageVersion::new(5, 1, 0),
        };
        let mut contract = PackageContract::new(
            PackageId::new("org.test.consumer").unwrap(),
            PackageVersion::new(1, 2, 0),
            "consumer",
        );
        contract.theory_dependencies.push(TheoryDependency {
            theory: key("theory.pitch"),
            provider: provider.clone(),
        });
        contract.model_dependencies.push(ModelDependency {
            theory: key("theory.pitch"),
            model: key("model.pitch.edo"),
            provider,
            required_capabilities: vec![key("capability.transpose")],
        });
        let component = ComponentContract::new(
            key("org.test.consumer.transpose"),
            ComponentKind::TypedTransform,
            "transpose",
            "consumer pitch values",
            "supply a consumer pitch value",
        );
        let identity = resolved_component(&contract, &component).identity;
        assert_eq!(identity.theories, ["theory.pitch@5.1.0"]);
        assert_eq!(identity.models, ["model.pitch.edo@5.1.0"]);
    }

    #[test]
    fn expansion_qualifies_package_version_component_and_effects() {
        let registry = registry();
        let source = "\
use org.test.tonal as tonal exposing [chord]
one = chord(root=:c)
changes = [one, tonal.chord(root=:d)]
motion = tonal.invert()
request = realize(one, with=tonal.render(), policy=tonal.pick(), constraints=[tonal.in_register()], seed=7)
";
        let expanded = compile(source, &registry).unwrap();
        let text = expanded.canonical();
        assert!(text.contains("use org.test.tonal@2.3.4 as tonal"));
        assert!(text.contains("org.test.tonal@2.3.4::org.test.tonal.chord"));
        assert!(text.contains("org.test.tonal@2.3.4::org.test.tonal.render"));
        assert!(text.contains("![pure,stochastic]"));
        assert_eq!(
            expanded.definitions[3].1.ty,
            DslType::RealizationRequest {
                source: Box::new(DslType::Domain {
                    package: "org.test.tonal@2.3.4".to_owned(),
                    sort: "org.test.tonal.chord".to_owned(),
                }),
                target: Box::new(DslType::Domain {
                    package: "org.test.tonal@2.3.4".to_owned(),
                    sort: "org.test.tonal.event".to_owned(),
                }),
            }
        );
        assert!(!expanded.identities.is_empty());
        assert!(!expanded.lints.is_empty());
    }

    #[test]
    fn package_ergonomic_expansions_match_stable_snapshots() {
        let registry = registry();
        let cases = [
            (
                "constructor",
                "use org.test.tonal as tonal exposing [chord]\n\
                 home = chord(root=:c)\n",
                include_str!("snapshots/package_constructor.expanded"),
            ),
            (
                "transform",
                "use org.test.tonal as tonal\n\
                 home = tonal.chord(root=:c)\n\
                 motion = tonal.invert() >> focus(:voices, tonal.invert(), model='test.model')\n\
                 moved = home |> motion\n",
                include_str!("snapshots/package_transform.expanded"),
            ),
            (
                "realization",
                "use org.test.tonal as tonal\n\
                 home = tonal.chord(root=:c)\n\
                 request = realize(home, with=tonal.render(), policy=tonal.pick(), constraints=[tonal.in_register()], seed=7)\n",
                include_str!("snapshots/package_realization.expanded"),
            ),
        ];

        for (name, source, expected) in cases {
            let actual = expand(source, &registry).unwrap();
            assert_eq!(actual, expected.trim_end(), "{name} expansion changed");
        }
    }

    #[test]
    fn two_same_named_components_coexist_when_qualified() {
        let mut registry = PackageRegistry::new(RegistryId::new("test.dsl.registry").unwrap());
        install(&mut registry, "org.test.alpha", false, DEFAULT_GUIDANCE);
        let registry = install(&mut registry, "org.test.beta", false, DEFAULT_GUIDANCE);
        let source = "\
use org.test.alpha as alpha
use org.test.beta as beta
a = alpha.invert()
b = beta.invert()
";
        let text = expand(source, &registry).unwrap();
        assert!(text.contains("org.test.alpha@2.3.4::org.test.alpha.invert"));
        assert!(text.contains("org.test.beta@2.3.4::org.test.beta.invert"));
    }

    #[test]
    fn exposed_collision_is_a_compile_error_with_remediation() {
        let mut registry = PackageRegistry::new(RegistryId::new("test.dsl.registry").unwrap());
        install(&mut registry, "org.test.alpha", false, DEFAULT_GUIDANCE);
        let registry = install(&mut registry, "org.test.beta", false, DEFAULT_GUIDANCE);
        let errors = compile(
            "use org.test.alpha exposing [invert]\nuse org.test.beta exposing [invert]\n",
            &registry,
        )
        .unwrap_err();
        assert_eq!(errors[0].code.as_ref(), "dsl.exposed-name-collision");
        assert!(errors[0].remediation.is_some());
    }

    #[test]
    fn ill_typed_transform_composition_fails_before_scheduling() {
        let registry = registry();
        let errors = compile(
            "use org.test.tonal as tonal\nbad = tonal.invert() >> tonal.emit()\n",
            &registry,
        )
        .unwrap_err();
        assert_eq!(
            errors[0].code.as_ref(),
            "dsl.transform-composition-mismatch"
        );
        assert!(errors[0].expanded_core.is_some());
    }

    #[test]
    fn generic_functions_are_capability_neutral_and_polymorphic() {
        let registry = registry();
        let expanded = compile("id(x: T) = x\nanswer = id(7)\n", &registry).unwrap();
        assert_eq!(expanded.definitions[1].1.ty, DslType::Integer);
    }

    #[test]
    fn focus_uses_validated_transform_focus_names() {
        let registry = registry();
        let expanded = compile(
            "use org.test.tonal as tonal\nfocused = focus(:voices, tonal.invert(), model='test.model')\n",
            &registry,
        )
        .unwrap();
        assert!(
            expanded
                .canonical()
                .contains("focus(model=test.model,name=voices,transform=org.test.tonal@2.3.4")
        );
    }

    #[test]
    fn packages_author_domain_diagnostics_without_scheduler_name_checks() {
        let fixtures = [
            (
                "org.test.tonal",
                FixtureGuidance {
                    applicability: "Spelling-aware tonal sonorities in the selected harmonic vocabulary.",
                    remediation: "Choose a chord degree admitted by the tonal vocabulary and preserve its spelling.",
                },
            ),
            (
                "org.test.modal",
                FixtureGuidance {
                    applicability: "Directional modal degrees admitted by the selected ascending or descending carrier.",
                    remediation: "Choose a degree on the active directional carrier or change the declared direction.",
                },
            ),
            (
                "org.test.cyclic",
                FixtureGuidance {
                    applicability: "Pointed-cycle phases owned by the declared complementary role partition.",
                    remediation: "Assign every phase exactly once and preserve the cycle's marked anchor.",
                },
            ),
        ];

        for (package, guidance) in fixtures {
            let mut registry =
                PackageRegistry::new(RegistryId::new(format!("test.dsl.{package}")).unwrap());
            let registry = install(&mut registry, package, true, guidance);
            let source = format!("use {package} as domain\nbad = domain.chord(degree=99)\n");
            let errors = compile(&source, &registry).unwrap_err();
            assert_eq!(errors[0].code.as_ref(), "dsl.package-constructor-rejected");
            assert!(errors[0].message.contains("degree 99 is outside this mode"));
            assert_eq!(
                errors[0].applicability.as_deref(),
                Some(guidance.applicability)
            );
            assert_eq!(errors[0].remediation.as_deref(), Some(guidance.remediation));
            assert!(
                errors[0]
                    .expanded_core
                    .as_deref()
                    .is_some_and(|core| core.contains(&format!("{package}@2.3.4")))
            );

            let source =
                format!("use {package} as domain\nbad = realize(7, with=domain.render())\n");
            let errors = compile(&source, &registry).unwrap_err();
            assert_eq!(errors[0].code.as_ref(), "dsl.realizer-source-mismatch");
            assert_eq!(
                errors[0].applicability.as_deref(),
                Some(guidance.applicability)
            );
            assert_eq!(errors[0].remediation.as_deref(), Some(guidance.remediation));

            let source = format!(
                "use {package} as domain\n\
                 home = domain.chord(root=:c)\n\
                 bad = realize(home, with=domain.render(), constraints=[domain.event_only()])\n"
            );
            let errors = compile(&source, &registry).unwrap_err();
            assert_eq!(errors[0].code.as_ref(), "dsl.constraint-source-mismatch");
            assert_eq!(
                errors[0].applicability.as_deref(),
                Some(guidance.applicability)
            );
            assert_eq!(errors[0].remediation.as_deref(), Some(guidance.remediation));
        }
    }

    #[test]
    fn format_and_expand_are_stable_across_round_trip() {
        let registry = registry();
        let source = "\
use org.test.tonal as tonal exposing [chord]
changes= [chord(root=:c),tonal.chord(root=:d)]
";
        let program = crate::parse(source).unwrap();
        let formatted = crate::unparse(&program);
        let formatted_twice = crate::unparse(&crate::parse(&formatted).unwrap());
        assert_eq!(formatted, formatted_twice);
        let first = compile(source, &registry).unwrap();
        let second = compile(&formatted, &registry).unwrap();
        assert_eq!(
            first.canonical(),
            second.canonical(),
            "semantic canonical form must ignore presentation coordinates"
        );
        assert_ne!(
            first.annotated(),
            second.annotated(),
            "annotated expansion must retain the current source coordinates"
        );
        assert_eq!(
            first
                .definitions
                .iter()
                .map(|(name, expression)| (name, expression.canonical()))
                .collect::<Vec<_>>(),
            second
                .definitions
                .iter()
                .map(|(name, expression)| (name, expression.canonical()))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            first
                .identities
                .iter()
                .map(|identity| &identity.core_id)
                .collect::<Vec<_>>(),
            second
                .identities
                .iter()
                .map(|identity| &identity.core_id)
                .collect::<Vec<_>>()
        );
    }
}
