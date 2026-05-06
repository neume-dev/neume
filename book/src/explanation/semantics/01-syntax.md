# Abstract syntax

The neume DSL's concrete syntax is defined by the tree-sitter
grammar at `grammars/neu/grammar.js`; this page is the *abstract*
syntax; the data the parse walker constructs.  The abstract syntax
is the domain of every interpretation function in this series.

## Notation

We write the abstract syntax as a BNF.  Lower-case names are
non-terminals; capitalised names are atomic forms parameterised by
their fields.  $A^{*}$ denotes a finite list of $A$, $A^{?}$ an
optional $A$, and $A \uplus B$ a disjoint sum.

## Top level

$$
\begin{array}{rcl}
\mathbf{Program}    &::=& \mathrm{Program}(\mathbf{Stmt}^{*}) \\[0.5ex]
\mathbf{Stmt} &::=&
      \mathrm{Directive}(\mathit{name}, \mathbf{Expr})            \\
   &|& \mathrm{TheoryDecl}(\mathit{axis}, \mathbf{Expr})           \\
   &|& \mathrm{BusDecl}(\mathit{name}, \mathbf{BusTarget}, \mathbf{AttrEntry}^{*}) \\
   &|& \mathrm{VoiceDecl}(\mathit{name}, \mathit{bus}, \mathbf{Expr}) \\
   &|& \mathrm{SectionDecl}(\mathit{name}, \mathbf{BarRange}, \mathit{name}^{*}, \mathit{strategy}^{?}) \\
   &|& \mathrm{ImprovDecl}(\mathit{kind}, \mathit{voice}, \mathbf{KwArg}^{*}, \mathbf{Expr}^{?}) \\
   &|& \mathrm{LensDecl}(\mathit{name}, \mathbf{Expr})            \\
   &|& \mathrm{LetDecl}(\mathit{name}, \mathbf{Expr})              \\
   &|& \mathrm{ImportDecl}(\mathit{src}, \mathit{alias}^{?})       \\
   &|& \mathrm{ExportDecl}(\mathit{name}^{*})                       \\
   &|& \mathrm{ModuleDecl}(\mathit{name}, \mathit{extends}^{*}, \mathbf{Stmt}^{*}) \\
   &|& \mathrm{MacroDecl}(\mathit{name}, \mathbf{ParamSpec}^{*}, \mathbf{Expr}) \\
   &|& \mathrm{ModDecl}(\mathit{name}, \mathbf{ModSource})         \\
   &|& \mathrm{SendDecl}(\mathit{name}, \mathbf{EffectChain})      \\
   &|& \mathrm{SceneDecl}(\mathit{name}, \mathbf{SceneBody})       \\
   &|& \mathrm{MappingDecl}(\mathit{surface}, \mathbf{MappingRule}^{*}, \mathit{kind}) \\
   &|& \mathrm{DeviceDecl}(\mathit{name}, \mathit{profile}, \mathbf{AttrEntry}^{*}) \\
   &|& \mathrm{SurfaceDecl}(\mathit{name}, \mathbf{SurfaceBody}) \\
   &|& \mathrm{CueDecl}(\mathit{name}, \mathbf{CueTrigger})        \\
   &|& \mathrm{OnCue}(\mathit{name}, \mathbf{Stmt}^{*})            \\
   &|& \mathrm{ConstraintDecl}(\mathit{name}, \mathbf{ParamSpec}^{*}, \mathbf{Expr}) \\
   &|& \mathrm{ZoomBlock}(\mathbf{ZoomSelector}, \mathbf{Stmt}^{*}) \\
   &|& \mathrm{HookDecl}(\mathit{event}, \mathbf{Stmt}^{*})        \\
   &|& \mathrm{AlbumDecl}(\mathit{name}, \mathbf{Expr})
\end{array}
$$

The two `kind` parameters distinguish bind ($:=$) vs declare ($=$)
forms; `MappingDecl` carries that flag.

## Expressions

$$
\begin{array}{rcl}
\mathbf{Expr} &::=&
      \mathrm{PitchAtom}(\mathit{midi} \in \mathbb{Z}, \mathit{original} \in \mathrm{String}) \\
   &|& \mathrm{Number}(\mathit{value} \in \mathbb{R}, \mathit{is\_float} \in \mathbb{B}) \\
   &|& \mathrm{Fraction}(\mathit{num} \in \mathbb{Z}, \mathit{den} \in \mathbb{Z}_{>0}) \\
   &|& \mathrm{Symbol}(\mathit{name} \in \mathrm{String}) \\
   &|& \mathrm{MiniString}(\mathit{source} \in \mathrm{String}) \\
   &|& \mathrm{StringLit}(\mathit{value} \in \mathrm{String}) \\
   &|& \mathrm{Identifier}(\mathit{name} \in \mathrm{String}) \\
   &|& \mathrm{Pipe}(\mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{Compose}(\mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{Stack}(\mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{BinOp}(\mathit{op} \in \{+, -, *, /\}, \mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{Unary}(\mathit{op} \in \{-, !\}, \mathbf{Expr}) \\
   &|& \mathrm{Call}(\mathit{func}, \mathbf{Expr}^{*}, \mathbf{KwArg}^{*}) \\
   &|& \mathrm{FieldAccess}(\mathbf{Expr}, \mathit{field}) \\
   &|& \mathrm{Index}(\mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{ListExpr}(\mathbf{Expr}^{*}) \\
   &|& \mathrm{Quote}(\mathit{ref}, \mathbf{Expr}) \\
   &|& \mathrm{At}(\mathbf{Expr}, \mathbf{Range}) \\
   &|& \mathrm{Match}(\mathbf{Expr}, \mathbf{Case}^{*}) \\
   &|& \mathrm{If}(\mathbf{Expr}, \mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{Let}(\mathit{name}, \mathbf{Expr}, \mathbf{Expr}) \\
   &|& \mathrm{Do}(\mathbf{DoBody}) \\
   &|& \mathrm{Perform}(\mathit{op}, \mathbf{Expr}^{*}) \\
   &|& \mathrm{Branch}(\mathit{tag}, \mathbf{Expr}) \\
   &|& \mathrm{Commit}(\mathit{tag})
\end{array}
$$

## Auxiliary forms

$$
\begin{array}{rcl}
\mathbf{KwArg}      &::=& \mathrm{KwArg}(\mathit{key}, \mathbf{Expr}) \\
\mathbf{ParamSpec}  &::=& \mathit{name} : \mathit{sort} \;[\,= \mathbf{Expr}\,] \\
\mathbf{AttrEntry}  &::=& \mathit{key} = v \quad (v \in \mathrm{JsonValue}) \\
\mathbf{BarRange}   &::=& [\mathit{start}, \mathit{end}] \quad (\mathit{start}, \mathit{end} \in \mathbb{N}) \\
\mathbf{Range}      &::=& \mathbf{BarRange} \uplus \{\text{tick}\}\times\mathbb{Z} \times \mathbb{Z} \uplus \{\text{cycle}\}\times\mathbb{N}\times\mathbb{N} \\
\mathbf{BusTarget}  &::=& \mathrm{Device}(\mathit{path}) \uplus \mathrm{Osc}(\mathit{addr}) \uplus \mathrm{Cv}(\mathit{pin}) \uplus \mathrm{Capability}(\mathbf{Expr}) \\
\mathbf{ModSource}  &::=& \mathrm{Lfo}(\mathbf{KwArg}^{*}) \uplus \mathrm{Env}(\mathbf{KwArg}^{*}) \uplus \mathrm{Follow}(\mathbf{Expr}, \mathbf{KwArg}^{*}) \uplus \mathrm{Cc}(\mathit{n}) \\
\mathbf{EffectChain}&::=& \mathit{kind} \cdot \mathbf{KwArg}^{*} \\
\mathbf{SceneBody}  &::=& (\text{mute}\,|\,\text{unmute}\,|\,\text{set}\,)^{*} \\
\mathbf{MappingRule}&::=& \mathbf{SensorPat} \to \mathbf{Expr} \,\,[\mathbf{Modifier}^{*}]
                              \uplus \mathrm{OnEvent}(\mathit{event}, \mathbf{SensorPat}, \mathbf{Stmt}) \\
\mathbf{SensorPat}  &::=& \mathit{kind}(\,\mathbf{Index}^{*}\,) \quad
                              (\mathit{kind} \in \{\text{pad,knob,fader,grid,encoder,fragment,...}\}) \\
\mathbf{Modifier}   &::=& \text{range}|\text{curve}|\text{smoothing}|\text{quantize}|\text{light}\;\;(\text{name} = \text{value}) \\
\mathbf{ZoomSelector}&::=& \text{section}\;\mathit{name} \uplus \text{voice}\;\mathit{name} \uplus \text{phrase}\;\mathit{name} \\
                    & & \uplus \text{tick}\;[a, b] \uplus \text{cycle}\;[a, b] \\
\mathbf{CueTrigger} &::=& \mathbf{Expr} \\
\mathbf{Case}       &::=& \mathbf{Pattern} \to \mathbf{Expr} \\
\mathbf{Pattern}    &::=& \mathit{name} \uplus \mathit{lit} \uplus \mathrm{Wildcard} \uplus \mathrm{Variant}(\mathit{tag}, \mathbf{Pattern}^{*}) \\
\mathbf{DoBody}     &::=& (\text{let}\,\mathit{name}\,=\,\mathbf{Expr}\,
                           |\,\text{handle}\,\mathit{op}(\mathbf{Pattern}^{*})\to\mathbf{Expr}\,
                           |\,\text{yield}\,\mathbf{Expr})^{*}
\end{array}
$$

## Scope and binding

The DSL has lexical scope.  A binding form (`Let`, `LetDecl`,
`MacroDecl`, `Lens`, `Mod`, `Send`, `BusDecl`, `VoiceDecl`,
`Module`, `Surface`, `Device`) introduces a name into the
*environment* (see [02-domains](02-domains.md) for the formal definition).

`Identifier` references are resolved against the environment in
scope at the reference site.  An unresolved name is a static error;
no implicit globals exist.

## Source-position annotation

Every AST node carries an *opaque* source-position field $\sigma$
(a $\mathbb{N}^2$ pair giving start/end byte offsets).  $\sigma$
plays no role in the denotation; it exists only for diagnostic
reporting.  We elide it in the BNF.

## Well-formedness vs. type-correctness

The BNF defines the *well-formed* abstract syntax.  A well-formed
program is *type-correct* iff every interpretation function below
is total on it; type errors are formalised as failure of the
relevant function and reported with $\sigma$.

> #### Implementation
>
> This BNF tracks
> `python/neume/notation/dsl_ast.py` exactly; both are derived
> from `grammars/neu/grammar.js` via the walker
> `python/neume/notation/walker.py`.  Any change to one must
> propagate to the others.