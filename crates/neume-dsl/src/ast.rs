//! Abstract syntax tree for the neume DSL.
//!
//! Every discriminator value is a stable string tag so programs
//! round-trip identically through JSON.

use serde::{Deserialize, Serialize};

/// One whole `.neu` file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Program {
    /// Top-level statements in source order.
    pub statements: Vec<Stmt>,
}

/// `key=value` argument to a call expression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KwArg {
    /// Argument name.
    pub key: String,
    /// Argument expression.
    pub value: Expr,
}

/// A scalar attribute value carried by `BusDecl` attribute entries.
///
/// Mirrors the JSON-value carrier with the four scalar
/// shapes the walker actually emits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttrValue {
    /// Integer attribute.
    Integer(i64),
    /// Floating-point attribute.
    Float(f64),
    /// String-quoted attribute (quotes already stripped).
    String(String),
    /// Bare identifier or fall-through token.
    Bare(String),
}

/// One `key=value` attribute entry on a `BusDecl`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttrEntry {
    /// Attribute name.
    pub key: String,
    /// Attribute scalar.
    pub value: AttrValue,
}

/// Bus-target discriminator.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BusTargetKind {
    /// `device 'profile'`.
    Device,
    /// `osc 'addr'`.
    Osc,
    /// `cv pin`.
    Cv,
    /// `midi 'port'`.
    Midi,
    /// `synth 'preset'` — the built-in default sound source.
    Synth,
}

/// A bus target: where a bus's events land.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BusTarget {
    /// Target discriminator.
    pub kind: BusTargetKind,
    /// Target value (profile name, OSC address, CV pin).
    pub value: String,
}

/// Body of a `bus` declaration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form")]
pub enum BusBody {
    /// `bus name : <bus_target>`.
    #[serde(rename = "target")]
    Target(BusTarget),
    /// `bus name = <expr>` (projection through another bus / chain).
    #[serde(rename = "projection")]
    Projection(Expr),
}

/// Time-unit of a `section` range.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SectionUnit {
    /// `bars RANGE`.
    Bars,
    /// `cycles RANGE`.
    Cycles,
    /// `gongans RANGE`.
    Gongans,
    /// `free` (no range).
    Free,
}

/// Voice clause on a section: explicit list, every declared voice
/// (`voices all`), or nothing said at all.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind")]
pub enum SectionVoices {
    /// `voices` clause absent.
    #[serde(rename = "unspecified")]
    #[default]
    Unspecified,
    /// `voices all`.
    #[serde(rename = "all")]
    All,
    /// `voices [a, b, c]`.
    #[serde(rename = "named")]
    Named {
        /// Voice identifiers in source order.
        names: Vec<String>,
    },
}

/// Theory-axis override on a section: `theory <axis> : <expr>`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionTheoryOverride {
    /// Axis identifier being overridden.
    pub axis: String,
    /// Override value expression.
    pub value: Expr,
}

/// Half-open `[start, end)` bar range used by `SectionDecl`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BarRange {
    /// First bar (inclusive).
    pub start: i64,
    /// One past the last bar (exclusive).
    pub end: i64,
}

/// Selector for a `zoom` or `at` block.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "selector")]
pub enum ZoomSelector {
    /// `section 'name'`.
    #[serde(rename = "section")]
    Section {
        /// Quoted section name.
        name: String,
    },
    /// `voice <name> [at <inner>]`.
    #[serde(rename = "voice")]
    Voice {
        /// Voice name (string-quoted or bare identifier).
        name: String,
        /// Optional inner selector for nested zoom.
        #[serde(default)]
        inner: Option<Box<ZoomSelector>>,
    },
    /// `phrase 'name'`.
    #[serde(rename = "phrase")]
    Phrase {
        /// Quoted phrase name.
        name: String,
    },
    /// `tick start..end`.
    #[serde(rename = "tick")]
    Tick {
        /// Tick range.
        range: BarRange,
    },
    /// `cycle start..end`.
    #[serde(rename = "cycle")]
    Cycle {
        /// Cycle range.
        range: BarRange,
    },
}

/// The expression union.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form")]
pub enum Expr {
    /// `C4`, `Eb5`, etc.
    #[serde(rename = "pitch")]
    PitchAtom {
        /// MIDI note number.
        midi: i32,
        /// Source spelling preserved for diagnostics and unparse.
        #[serde(default)]
        original: String,
    },
    /// Integer or float literal, optionally suffixed with a unit
    /// (`200ms`, `8hz`, `20cents`, `4dB`, ...). The unit is opaque
    /// at the syntax level; downstream interpreters give it meaning.
    #[serde(rename = "number")]
    Number {
        /// Numeric value.
        value: f64,
        /// `true` if the source spelling carried a decimal point.
        #[serde(default)]
        is_float: bool,
        /// Unit suffix, empty when absent.
        #[serde(default)]
        unit: String,
    },
    /// `numerator/denominator`.
    #[serde(rename = "fraction")]
    Fraction {
        /// Numerator.
        numerator: i64,
        /// Denominator.
        denominator: i64,
    },
    /// `:keyword` enum-like option.
    #[serde(rename = "symbol")]
    Symbol {
        /// Symbol name (no leading colon).
        name: String,
    },
    /// `"bd ~ [bd cp] sn"` Tidal-style mini-notation literal.
    #[serde(rename = "mini")]
    MiniString {
        /// Mini-notation source (quotes stripped).
        source: String,
    },
    /// `'plain text'`.
    #[serde(rename = "string")]
    StringLit {
        /// Literal value (quotes stripped).
        value: String,
    },
    /// Bare identifier reference.
    #[serde(rename = "ident")]
    Identifier {
        /// Identifier text.
        name: String,
    },
    /// `left |> right` lens application.
    #[serde(rename = "pipe")]
    Pipe {
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// `left >> right` sequential composition.
    #[serde(rename = "compose")]
    Compose {
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// `left || right` parallel composition.
    #[serde(rename = "stack")]
    Stack {
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// Numeric or arithmetic binary op.
    #[serde(rename = "binop")]
    BinOp {
        /// Operator literal: `+`, `-`, `*`, `/`.
        op: String,
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// Unary prefix expression.
    #[serde(rename = "unary")]
    Unary {
        /// Operator literal (`-`, `!`).
        op: String,
        /// Operand.
        operand: Box<Expr>,
    },
    /// `f(arg1, key=arg2, ...)`.
    #[serde(rename = "call")]
    Call {
        /// Function-name token.
        func: String,
        /// Positional arguments in source order.
        #[serde(default)]
        args: Vec<Expr>,
        /// Keyword arguments in source order.
        #[serde(default)]
        kwargs: Vec<KwArg>,
    },
    /// `obj.field`.
    #[serde(rename = "field")]
    FieldAccess {
        /// Receiver.
        obj: Box<Expr>,
        /// Field name.
        field_name: String,
    },
    /// `obj[index]`.
    #[serde(rename = "index")]
    Index {
        /// Receiver.
        obj: Box<Expr>,
        /// Index expression.
        index: Box<Expr>,
    },
    /// `[a, b, c]`.
    #[serde(rename = "list")]
    ListExpr {
        /// Items in source order.
        #[serde(default)]
        items: Vec<Expr>,
    },
    /// `(a, b, c)` tuple, two or more elements.
    #[serde(rename = "tuple")]
    TupleExpr {
        /// Tuple components in source order.
        items: Vec<Expr>,
    },
    /// `a.b.c` qualified identifier path.
    #[serde(rename = "qualified")]
    QualifiedIdent {
        /// Path components in source order; always at least two.
        parts: Vec<String>,
    },
    /// `if cond then a else b`.
    #[serde(rename = "if")]
    If {
        /// Condition expression.
        cond: Box<Expr>,
        /// Then-branch expression.
        then: Box<Expr>,
        /// Else-branch expression.
        otherwise: Box<Expr>,
    },
    /// `let name = value in body`.
    #[serde(rename = "let_in")]
    Let {
        /// Bound name.
        name: String,
        /// Right-hand value.
        value: Box<Expr>,
        /// Body the binding is in scope for.
        body: Box<Expr>,
    },
    /// `match scrutinee with cases end`.
    #[serde(rename = "match")]
    Match {
        /// Scrutinee.
        scrutinee: Box<Expr>,
        /// One arm per source case.
        cases: Vec<MatchCase>,
    },
    /// `do { stmts } end`.
    #[serde(rename = "do")]
    Do {
        /// Body statements in source order.
        body: Vec<DoStmt>,
    },
    /// `quote ref into lens`.
    #[serde(rename = "quote")]
    Quote {
        /// Qualified-ident path being quoted.
        path: Vec<String>,
        /// Lens applied to the quote.
        lens: Box<Expr>,
    },
    /// `expr at <selector>`.
    #[serde(rename = "at")]
    At {
        /// Inner expression being focused.
        inner: Box<Expr>,
        /// Zoom selector controlling the focus.
        range: ZoomSelector,
    },
    /// `perform op(arg1, arg2, ...)`.
    #[serde(rename = "perform")]
    Perform {
        /// Operation identifier.
        op: String,
        /// Arguments in source order.
        #[serde(default)]
        args: Vec<Expr>,
    },
    /// `branch :tag body`.
    #[serde(rename = "branch")]
    Branch {
        /// Branch tag (the `:tag` symbol body).
        tag: String,
        /// Body expression.
        body: Box<Expr>,
    },
    /// `commit :tag`.
    #[serde(rename = "commit")]
    Commit {
        /// Commit tag.
        tag: String,
    },
    /// `arc [items] curve :curve` (album-level structural arc).
    #[serde(rename = "arc")]
    Arc {
        /// Items composed along the arc, in source order.
        items: Vec<Expr>,
        /// Curve identifier (e.g. `:sunset`, `:rising`).
        curve: String,
    },
    /// `automate :curve from FROM to TO over SPAN UNIT`. Denotes a
    /// parameter-curve `ControlSignal` between two endpoints over the
    /// given span (e.g. `automate :exp from 200 to 6000 over 8 bars`).
    #[serde(rename = "automate")]
    Automate {
        /// Curve identifier (`:exp`, `:linear`, `:bezier`, ...).
        curve: String,
        /// Starting value.
        from: Box<Expr>,
        /// Ending value.
        to: Box<Expr>,
        /// Span quantity (e.g. `8` for `8 bars`).
        span: Box<Expr>,
        /// Span unit identifier (e.g. `bars`, `beats`, `ms`).
        unit: String,
    },
    /// `loop forever EXPR` (coinductive: infinite unfold).
    #[serde(rename = "loop")]
    LoopForever {
        /// Body expression, repeatedly yielded.
        body: Box<Expr>,
    },
    /// `cycle EXPR` (lazy infinite repetition of `body`).
    #[serde(rename = "cycle")]
    Cycle {
        /// Body expression repeated each iteration.
        body: Box<Expr>,
    },
    /// `weighted_choice [(p1, x1), (p2, x2), ...]` (probabilistic
    /// selection; semantics in the Probabilistic sub-Theory).
    #[serde(rename = "weighted_choice")]
    WeightedChoice {
        /// Items, expected to be `(weight, value)` tuples.
        items: Vec<Expr>,
    },
    /// `Name { field = value, ... }` record constructor.
    #[serde(rename = "record")]
    RecordExpr {
        /// Record type name (dotted path joined with `.`).
        name: Vec<String>,
        /// Field assignments, in source order.
        fields: Vec<KwArg>,
    },
}

/// One arm of a `match ... with ... end` expression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchCase {
    /// The pattern that drives the arm.
    pub pat: MatchPattern,
    /// The arm body that runs when `pat` matches.
    pub body: Expr,
}

/// Short or long form of a `lens` declaration body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "form")]
pub enum LensBody {
    /// `lens name = expr`.
    #[serde(rename = "short")]
    Short {
        /// Body expression.
        expr: Expr,
    },
    /// `lens name : source -> target [where rules ...] [complement
    /// names...] end`.
    #[serde(rename = "long")]
    Long {
        /// Source sort identifier.
        source: String,
        /// Target sort identifier.
        target: String,
        /// `lhs |-> rhs` rewrite rules, in source order.
        #[serde(default)]
        rules: Vec<LensRule>,
        /// Complement field identifiers, in source order.
        #[serde(default)]
        complement: Vec<String>,
    },
}

/// One rewrite rule inside a long-form lens body: `lhs |-> rhs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LensRule {
    /// Pattern matched on the source side.
    pub lhs: Expr,
    /// Image expressed on the target side.
    pub rhs: Expr,
}

/// One parameter on a parametric module: `name [: sort] [= default]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModuleParam {
    /// Parameter name.
    pub name: String,
    /// Sort identifier (e.g. `Pitch`, `Tempo`), empty when omitted.
    #[serde(default)]
    pub sort: String,
    /// Default-value expression, `None` when omitted.
    #[serde(default)]
    pub default: Option<Expr>,
}

/// `state name = expr` clause inside an `improv` declaration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImprovState {
    /// State variable name.
    pub name: String,
    /// Initial value expression.
    pub value: Expr,
}

/// One clause of an algebraic-effect `handler do ... end` block:
/// `op(params,...) -> body`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HandlerClause {
    /// Effect operation name.
    pub op: String,
    /// Bound parameter names, in source order.
    #[serde(default)]
    pub params: Vec<String>,
    /// Body expression evaluated when `op` is performed.
    pub body: Expr,
}

/// A match pattern shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "pat")]
pub enum MatchPattern {
    /// Bare identifier binding.
    #[serde(rename = "ident")]
    Identifier {
        /// Bound name.
        name: String,
    },
    /// `:tag` symbol.
    #[serde(rename = "symbol")]
    Symbol {
        /// Symbol body (no leading colon).
        name: String,
    },
    /// Integer literal pattern.
    #[serde(rename = "integer")]
    Integer {
        /// Literal value.
        value: i64,
    },
    /// String literal pattern (quotes stripped).
    #[serde(rename = "string")]
    StringLit {
        /// Literal value.
        value: String,
    },
    /// `_` wildcard.
    #[serde(rename = "wildcard")]
    Wildcard,
}

/// One step inside a `do { ... } end` block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do")]
pub enum DoStmt {
    /// `let name = value`.
    #[serde(rename = "let")]
    Let {
        /// Bound name.
        name: String,
        /// Right-hand value.
        value: Expr,
    },
    /// `yield value`.
    #[serde(rename = "yield")]
    Yield {
        /// Value yielded into the do-block's stream.
        value: Expr,
    },
    /// Bare expression executed for its effect.
    #[serde(rename = "expr")]
    Expr {
        /// The bare expression.
        value: Expr,
    },
}

/// The top-level statement union.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "stmt")]
pub enum Stmt {
    /// `@bpm 128`, `@key C`.
    #[serde(rename = "directive")]
    Directive {
        /// Directive name (always begins with `@`).
        name: String,
        /// Directive value expression.
        value: Expr,
    },
    /// `theory pitch : 12-TET`.
    #[serde(rename = "theory")]
    TheoryDecl {
        /// Axis name.
        axis: String,
        /// Right-hand recipe expression.
        value: Expr,
    },
    /// `bus drums @ ch=10 : device 'Elektron/Digitakt'`.
    #[serde(rename = "bus")]
    BusDecl {
        /// Bus identifier.
        name: String,
        /// `:` target or `=` projection body.
        body: BusBody,
        /// Attribute entries in source order.
        #[serde(default)]
        attrs: Vec<AttrEntry>,
    },
    /// `voice kick on drums = "bd ~" |> humanize`.
    #[serde(rename = "voice")]
    VoiceDecl {
        /// Voice identifier.
        name: String,
        /// Bus the voice plays on.
        bus: String,
        /// Voice body expression.
        body: Expr,
    },
    /// `loop 'name' [voices (all | [..])]`. Session-view counterpart
    /// to `SectionDecl`: the named cell loops on launch until
    /// `stop_track` clears it. No bar range.
    #[serde(rename = "loop")]
    LoopDecl {
        /// Loop identifier (quotes stripped).
        name: String,
        /// Selected voices, or all of them, or none specified.
        #[serde(default)]
        voices: SectionVoices,
    },
    /// `section 'A' (bars|cycles|gongans RANGE | free)
    /// [voices (all | [..])] [strategy id] [scene id] [intensity expr]
    /// [theory id : expr]`.
    #[serde(rename = "section")]
    SectionDecl {
        /// Section identifier (quotes stripped).
        name: String,
        /// Which time-unit the range counts in, or `Free`.
        unit: SectionUnit,
        /// Range in the chosen unit; `None` when `unit == Free`.
        #[serde(default)]
        range: Option<BarRange>,
        /// Selected voices, or all of them, or none specified.
        #[serde(default)]
        voices: SectionVoices,
        /// Strategy identifier; empty when omitted.
        #[serde(default)]
        strategy: String,
        /// Scene identifier; empty when omitted.
        #[serde(default)]
        scene: String,
        /// Intensity expression; `None` when omitted.
        #[serde(default)]
        intensity: Option<Expr>,
        /// Theory override (axis name + value expression) when present.
        #[serde(default)]
        theory_override: Option<SectionTheoryOverride>,
    },
    /// `improv kernel <kind> on <voices,...> [opts] [seed expr]
    /// [state name = expr ...] [handler do op(...) -> body ... end]`.
    #[serde(rename = "improv")]
    ImprovDecl {
        /// Kernel kind.
        kind: String,
        /// One or more target voice identifiers.
        voices: Vec<String>,
        /// Option keyword arguments.
        #[serde(default)]
        options: Vec<KwArg>,
        /// Optional seed expression.
        #[serde(default)]
        seed: Option<Expr>,
        /// `state name = expr` declarations, in source order.
        #[serde(default)]
        state: Vec<ImprovState>,
        /// Effect-handler clauses, empty when no `handler do` block.
        #[serde(default)]
        handler: Vec<HandlerClause>,
    },
    /// `lens name = expr`.
    #[serde(rename = "lens")]
    LensDecl {
        /// Lens name.
        name: String,
        /// Short or long form.
        body: LensBody,
    },
    /// `let name = expr`.
    #[serde(rename = "let")]
    LetDecl {
        /// Bound name.
        name: String,
        /// Right-hand expression.
        value: Expr,
    },
    /// `import 'src' [as alias]`.
    #[serde(rename = "import")]
    ImportDecl {
        /// Import source (quotes stripped).
        source: String,
        /// Optional alias; empty when omitted.
        #[serde(default)]
        alias: String,
    },
    /// `export name1, name2`.
    #[serde(rename = "export")]
    ExportDecl {
        /// Exported names in source order.
        names: Vec<String>,
    },
    /// `module name [extends a, b] [exports x, y] body end`.
    #[serde(rename = "module")]
    ModuleDecl {
        /// Module name.
        name: String,
        /// Module parameters, in source order. Empty when the module
        /// header carries no parameter list.
        #[serde(default)]
        params: Vec<ModuleParam>,
        /// Names of modules this one extends.
        #[serde(default)]
        extends: Vec<String>,
        /// Names this module re-exports.
        #[serde(default)]
        exports: Vec<String>,
        /// Body statements.
        body: Vec<Stmt>,
    },
    /// `cue 'name' = trigger`.
    #[serde(rename = "cue")]
    CueDecl {
        /// Cue name (quotes stripped).
        name: String,
        /// Trigger expression.
        trigger: Expr,
    },
    /// `on cue 'name' : body`.
    #[serde(rename = "on_cue")]
    OnCueDecl {
        /// Cue name being responded to.
        name: String,
        /// Body expression that runs when the cue fires.
        body: Expr,
    },
    /// `constraint name(params) = body`.
    #[serde(rename = "constraint")]
    ConstraintDecl {
        /// Constraint name.
        name: String,
        /// Parameter names in source order.
        #[serde(default)]
        params: Vec<String>,
        /// Constraint body expression.
        body: Expr,
    },
    /// `zoom <selector> : body end`.
    #[serde(rename = "zoom")]
    ZoomBlock {
        /// Zoom selector.
        selector: ZoomSelector,
        /// Body statements.
        body: Vec<Stmt>,
    },
    /// `@on_load body end` (and the on_save / on_export / on_compile siblings).
    #[serde(rename = "hook")]
    HookDecl {
        /// Hook event tag including the leading `@`.
        event: String,
        /// Body statements.
        body: Vec<Stmt>,
    },
    /// `album name = expr`.
    #[serde(rename = "album")]
    AlbumDecl {
        /// Album name.
        name: String,
        /// Album body expression.
        value: Expr,
    },
    /// `macro name [range] [(params)] = body | controls ...`.
    #[serde(rename = "macro")]
    MacroDecl {
        /// Macro name.
        name: String,
        /// Optional `lo..hi` numeric range.
        #[serde(default)]
        range: Option<MacroRange>,
        /// Parameter list (empty when no parens).
        #[serde(default)]
        params: Vec<MacroParam>,
        /// Macro body: a single expression, or a list of controls.
        body: MacroBody,
    },
    /// `mod name = <mod-source>`.
    #[serde(rename = "mod")]
    ModDecl {
        /// Modulation name.
        name: String,
        /// Source kind.
        source: ModSource,
    },
    /// `send name : <effect-chain>`.
    #[serde(rename = "send")]
    SendDecl {
        /// Send name.
        name: String,
        /// Effect chain.
        chain: EffectChain,
    },
    /// `scene 'name' = <actions>`.
    #[serde(rename = "scene")]
    SceneDecl {
        /// Scene name (quotes stripped).
        name: String,
        /// Scene actions in source order.
        body: Vec<SceneAction>,
    },
    /// `device name = profile { attrs }`.
    #[serde(rename = "device")]
    DeviceDecl {
        /// Local device name.
        name: String,
        /// Profile path (qualified ident parts).
        profile: Vec<String>,
        /// Attribute entries.
        #[serde(default)]
        attrs: Vec<AttrEntry>,
    },
    /// `surface name <clauses>`.
    #[serde(rename = "surface")]
    SurfaceDecl {
        /// Surface name.
        name: String,
        /// Surface clauses in source order.
        body: Vec<SurfaceClause>,
    },
    /// `mapping surface = | := <rules> end`.
    #[serde(rename = "mapping")]
    MappingDecl {
        /// Surface identifier.
        surface: String,
        /// `:=` if the mapping is bind, `=` if it is declare.
        is_bind: bool,
        /// Mapping rules in source order.
        rules: Vec<MappingRule>,
    },
    /// `record Name where ...field-list... DEDENT`. Declares a
    /// product-type sort: ADTs / records in the denotational table.
    #[serde(rename = "record")]
    RecordDecl {
        /// Record name.
        name: String,
        /// Field declarations in source order.
        fields: Vec<RecordField>,
    },
}

/// One field on a record declaration: `name : sort`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordField {
    /// Field name.
    pub name: String,
    /// Field sort.
    pub sort: SortExpr,
}

/// A sort (type) expression. Bare identifiers, qualified paths, and
/// parametric indexing (`Pattern[T]`) cover the surface today.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "sort")]
pub enum SortExpr {
    /// `Identifier`.
    #[serde(rename = "ident")]
    Identifier {
        /// Sort name.
        name: String,
    },
    /// `a.b.c` qualified sort.
    #[serde(rename = "qualified")]
    Qualified {
        /// Path segments.
        parts: Vec<String>,
    },
    /// `Base[T1, T2, ...]` indexed sort (parametric types, GADT-style
    /// indexed families, higher-kinded shapes).
    #[serde(rename = "index")]
    Index {
        /// Base sort name (path joined with `.`).
        base: Vec<String>,
        /// Index parameters.
        params: Vec<SortExpr>,
    },
}

/// Numeric range carried by a macro decl.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroRange {
    /// Lower bound.
    pub lo: f64,
    /// Upper bound.
    pub hi: f64,
}

/// One macro parameter `name [: sort] [= default]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroParam {
    /// Parameter name.
    pub name: String,
    /// Optional sort identifier.
    #[serde(default)]
    pub sort: Option<String>,
    /// Optional default expression.
    #[serde(default)]
    pub default: Option<Expr>,
}

/// One macro control row `target lo..hi [unit]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroControl {
    /// Target qualified-ident path.
    pub target: Vec<String>,
    /// Lower bound expression.
    pub range_low: Expr,
    /// Upper bound expression.
    pub range_high: Expr,
    /// Optional unit identifier.
    #[serde(default)]
    pub unit: Option<String>,
}

/// `MacroDecl` body: an expression, or a list of control rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "macro_body")]
pub enum MacroBody {
    /// `= expr`.
    #[serde(rename = "expr")]
    Expr {
        /// Macro body expression.
        body: Expr,
    },
    /// `controls c1 c2 ...`.
    #[serde(rename = "controls")]
    Controls {
        /// Control rows in source order.
        rows: Vec<MacroControl>,
    },
}

/// One `mod ... = <source>` source kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mod_source")]
pub enum ModSource {
    /// `lfo k1=v1 k2=v2 ...`.
    #[serde(rename = "lfo")]
    Lfo {
        /// Keyword arguments.
        kwargs: Vec<KwArg>,
    },
    /// `env k1=v1 ... [trigger expr]`.
    #[serde(rename = "env")]
    Env {
        /// Keyword arguments.
        kwargs: Vec<KwArg>,
        /// Optional `trigger` expression.
        #[serde(default)]
        trigger: Option<Expr>,
    },
    /// `env.follow source [k=v ...]`.
    #[serde(rename = "follow")]
    Follow {
        /// Source expression to follow.
        source: Expr,
        /// Keyword arguments.
        #[serde(default)]
        kwargs: Vec<KwArg>,
    },
    /// `cc N`.
    #[serde(rename = "cc")]
    Cc {
        /// CC number.
        number: i64,
    },
    /// Bare expression.
    #[serde(rename = "expr")]
    Expr {
        /// Source expression.
        body: Expr,
    },
}

/// Effect chain carried by a `send` declaration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectChain {
    /// Effect kind identifier.
    pub kind: String,
    /// Keyword arguments.
    #[serde(default)]
    pub kwargs: Vec<KwArg>,
}

/// One scene action.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "scene_action")]
pub enum SceneAction {
    /// `mute [v1, v2, ...]`.
    #[serde(rename = "mute")]
    Mute {
        /// Voices to mute.
        voices: Vec<String>,
    },
    /// `unmute all` or `unmute [v1, v2, ...]`.
    #[serde(rename = "unmute")]
    Unmute {
        /// Voices to unmute, or `None` for `all`.
        #[serde(default)]
        voices: Option<Vec<String>>,
    },
    /// `target.path = value`.
    #[serde(rename = "set")]
    Set {
        /// Target qualified path.
        target: Vec<String>,
        /// Value expression.
        value: Expr,
    },
}

/// One surface-decl clause.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "surface_clause")]
pub enum SurfaceClause {
    /// `layout expr`.
    #[serde(rename = "layout")]
    Layout {
        /// Layout expression.
        body: Expr,
    },
    /// `control_protocol 'name'`.
    #[serde(rename = "control_protocol")]
    ControlProtocol {
        /// Protocol name (quotes stripped).
        protocol: String,
    },
    /// `caps expr`.
    #[serde(rename = "caps")]
    Caps {
        /// Capability expression.
        body: Expr,
    },
}

/// One `mapping ...` rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mapping_rule")]
pub enum MappingRule {
    /// `<sensor> -> target [(modifiers)]`.
    #[serde(rename = "binding")]
    Binding {
        /// Sensor pattern.
        sensor: SensorPat,
        /// Target expression.
        target: Expr,
        /// Optional binding modifiers.
        #[serde(default)]
        modifiers: Vec<BindingModifier>,
    },
    /// `on press|release|hold <sensor> [N ms]: <body>`.
    #[serde(rename = "event")]
    Event {
        /// Event kind.
        event: EventKind,
        /// Sensor pattern.
        sensor: SensorPat,
        /// Optional duration expression.
        #[serde(default)]
        duration_ms: Option<Expr>,
        /// Action expression fired when the event triggers.
        action: Box<Expr>,
    },
}

/// Event-rule kind.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EventKind {
    /// `press`.
    Press,
    /// `release`.
    Release,
    /// `hold`.
    Hold,
}

/// One sensor pattern `kind [index]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SensorPat {
    /// Sensor kind identifier (`pad`, `knob`, `fader`, `grid`, ...).
    pub kind: String,
    /// Optional sensor index.
    #[serde(default)]
    pub index: Option<SensorIndex>,
}

/// Sensor index shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "sensor_index")]
pub enum SensorIndex {
    /// Single integer index.
    #[serde(rename = "integer")]
    Integer {
        /// The integer value.
        value: i64,
    },
    /// `(row, col)` pair.
    #[serde(rename = "pair")]
    Pair {
        /// Row index.
        row: i64,
        /// Column index.
        col: i64,
    },
    /// `[a, b, c]` explicit list.
    #[serde(rename = "list")]
    List {
        /// Integer values in order.
        values: Vec<i64>,
    },
    /// `start..end` range.
    #[serde(rename = "range")]
    Range {
        /// Range value.
        range: BarRange,
    },
    /// `(rows, cols)` 2-D range.
    #[serde(rename = "range_pair")]
    RangePair {
        /// Row range.
        rows: BarRange,
        /// Column range.
        cols: BarRange,
    },
    /// `:tag` symbol.
    #[serde(rename = "symbol")]
    Symbol {
        /// Symbol body.
        name: String,
    },
}

/// One binding modifier `key [= value]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BindingModifier {
    /// Modifier key.
    pub key: String,
    /// Optional value expression.
    #[serde(default)]
    pub value: Option<Expr>,
}
