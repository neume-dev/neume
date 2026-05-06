//! Abstract syntax tree for the neume DSL.
//!
//! Tracks `python/neume/notation/dsl_ast.py` one-for-one. Every
//! discriminator value matches the legacy `form` / `stmt` tags so
//! programs round-trip identically through JSON.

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
/// Mirrors the legacy `JsonValue` carrier with the four scalar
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
}

/// A bus target: where a bus's events land.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BusTarget {
    /// Target discriminator.
    pub kind: BusTargetKind,
    /// Target value (profile name, OSC address, CV pin).
    pub value: String,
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
    /// Integer or float literal.
    #[serde(rename = "number")]
    Number {
        /// Numeric value.
        value: f64,
        /// `true` if the source spelling carried a decimal point.
        #[serde(default)]
        is_float: bool,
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
}

/// One arm of a `match ... with ... end` expression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchCase {
    /// The pattern that drives the arm.
    pub pat: MatchPattern,
    /// The arm body that runs when `pat` matches.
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
        /// Target.
        target: BusTarget,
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
    /// `section 'A' bars 0..16 voices [kick, snare] strategy basic`.
    #[serde(rename = "section")]
    SectionDecl {
        /// Section identifier (quotes stripped).
        name: String,
        /// Bar range.
        bars: BarRange,
        /// Voice identifiers in source order.
        #[serde(default)]
        voices: Vec<String>,
        /// Strategy identifier; empty when omitted.
        #[serde(default)]
        strategy: String,
    },
    /// `improv kernel <kind> on <voice> [opts] seed <expr>`.
    #[serde(rename = "improv")]
    ImprovDecl {
        /// Kernel kind.
        kind: String,
        /// Voice identifier.
        voice: String,
        /// Option keyword arguments.
        #[serde(default)]
        options: Vec<KwArg>,
        /// Optional seed expression.
        #[serde(default)]
        seed: Option<Expr>,
    },
    /// `lens name = expr`.
    #[serde(rename = "lens")]
    LensDecl {
        /// Lens name.
        name: String,
        /// Lens body expression.
        body: Expr,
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
}
