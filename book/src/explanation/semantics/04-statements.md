# Statements

The top-level interpretation. Statements transform a program state (an environment + a bus topology + a schedule + a section list) into the next state.

## Surface

`Stmt` is the closed disjunction in [Reference: declarations](../../reference/declarations.md). We focus here on the load-bearing forms:

- `theory AXIS : RECIPE`
- `bus NAME [@ ATTRS] : TARGET`  or  `bus NAME = EXPR`
- `voice NAME on BUS = EXPR`
- `section 'NAME' bars LO..HI voices SELECTOR`
- `let NAME = EXPR`
- `send NAME : EFFECT KW=V`
- `send SRC -> TGT amount=DB`
- `group NAME { MEMBERS } volume=DB pan=X`
- `param HOST.PARAM = EXPR`

Other forms (`module`, `record`, `transform`, `macro`, `improv kernel`, etc.) follow the same pattern; they are covered in dedicated chapters or omitted for compactness.

## Semantic domain

The program state is

$$
\mathsf{State} = \mathsf{Env} \times \mathsf{BusTopology} \times \mathsf{Schedule} \times \mathsf{Sections} \times \mathsf{Theta}
$$

where:

- $\mathsf{Env}$ is the value environment.
- $\mathsf{BusTopology}$ is a map from bus names to bus values (target, channel, projection).
- $\mathsf{Schedule}$ is $\mathsf{Ident} \rightharpoonup \mathsf{Pattern}\,\mathsf{MidiEvent}$ keyed by voice name.
- $\mathsf{Sections}$ is a list of `Section { name, range, voices, ... }`.
- $\Theta$ is the per-axis recipe binding.

The statement interpretation is

$$
\llbracket \cdot \rrbracket : \mathsf{Stmt} \to \mathsf{State} \to \mathsf{State}.
$$

A program is the left-fold of statements over the initial state:

$$
\llbracket [\sigma_1, \ldots, \sigma_n] \rrbracket = \llbracket \sigma_n \rrbracket \circ \cdots \circ \llbracket \sigma_1 \rrbracket.
$$

## Interpretation

### Theory declaration

$$
\llbracket \mathsf{theory}\,a : r \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B, S, \Sigma, \Theta[a \mapsto r])
$$

assuming $r$ is registered in the recipe registry on axis $a$; otherwise $\bot$.

### Let declaration

$$
\llbracket \mathsf{let}\,x = e \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho[x \mapsto \llbracket e \rrbracket\,\rho], B, S, \Sigma, \Theta).
$$

### Bus declaration (target form)

$$
\llbracket \mathsf{bus}\,n\,[@\,\alpha]\,:\,T \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B[n \mapsto \mathsf{BusValue}(T, \alpha)], S, \Sigma, \Theta).
$$

### Bus declaration (projection form)

$$
\llbracket \mathsf{bus}\,n = e \rrbracket\,(\rho, B, S, \Sigma, \Theta) =
\begin{cases}
(\rho, B[n \mapsto v], S, \Sigma, \Theta) & \text{if } \llbracket e \rrbracket\,\rho = v\ \text{a bus value} \\
\bot & \text{otherwise}.
\end{cases}
$$

### Voice declaration

$$
\llbracket \mathsf{voice}\,n\,\mathsf{on}\,b = e \rrbracket\,(\rho, B, S, \Sigma, \Theta) =
\begin{cases}
(\rho, B, S[n \mapsto p], \Sigma, \Theta) & \text{if } \llbracket e \rrbracket\,\rho = \mathsf{Pattern}(p) \\
\bot & \text{otherwise}.
\end{cases}
$$

The schedule slot is keyed by voice name; the bus assignment is tracked separately in metadata (one part of the bus topology slot).

### Section declaration

$$
\llbracket \mathsf{section}\,n\,\mathsf{bars}\,\ell..h\,\mathsf{voices}\,V \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B, S, \Sigma \cup \{(\mathsf{Section}\,n\,\ell\,h\,V)\}, \Theta).
$$

### Send declaration

$$
\llbracket \mathsf{send}\,n : \varepsilon\,\alpha \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B[n \mapsto \mathsf{SendReturn}(\varepsilon, \alpha)], S, \Sigma, \Theta).
$$

### Send route

$$
\llbracket \mathsf{send}\,s \to t\,\alpha \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B[t \mapsto B(t).\mathsf{add\_input}(s, \alpha)], S, \Sigma, \Theta).
$$

### Group declaration

$$
\llbracket \mathsf{group}\,n\,\{m_1, \ldots, m_k\}\,\alpha \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B[n \mapsto \mathsf{Group}([m_1, \ldots, m_k], \alpha)], S, \Sigma, \Theta).
$$

### Parameter mapping

$$
\llbracket \mathsf{param}\,h.p = e \rrbracket\,(\rho, B, S, \Sigma, \Theta) = (\rho, B[h \mapsto B(h).\mathsf{set\_param}(p, \llbracket e \rrbracket\,\rho)], S, \Sigma, \Theta).
$$

When `e` evaluates to a `Value::Evaluator`, the parameter is mapped to a stream rather than a constant.

## Well-formedness

A program is *well-formed* under a typing context $\Gamma$ and a theory context $\Theta$ when every statement type-checks and no statement references an undefined name. The judgement $\Gamma; \Theta \vdash P\,\mathsf{wf}$ holds when:

- Every `voice` references a previously declared `bus`.
- Every `section` references previously declared voices.
- Every `send` route refers to declared sources and targets.
- Every `group` member is a declared voice / bus.
- Every `param HOST.PARAM` references a declared host with a parameter named `PARAM`.

The walker enforces these checks at parse time; ill-formed programs surface as `WalkError` variants.

## Soundness

The schedule pass at [`crates/neume-dsl/src/schedule.rs`](https://github.com/neume-lang/neume/blob/main/crates/neume-dsl/src/schedule.rs) implements the statement interpretation. The property-test harness verifies:

- **Determinism**: $\llbracket P \rrbracket(s_0)$ depends only on $P$ and $s_0$ (no hidden state).
- **Compositionality**: $\llbracket [s_1, s_2] \rrbracket = \llbracket s_2 \rrbracket \circ \llbracket s_1 \rrbracket$.
- **Idempotence of well-formedness**: a program that parses runs to a non-$\bot$ state.

## What is intentionally not modelled

- **Module imports**: the `import 'path'` statement triggers a separate parser invocation on the imported file. It operationally merges the imported declarations into the importing program's state; no categorical pushout property is claimed, and we elide the file-system layer here.
- **Macro expansion**: macros are expanded at parse time; the semantics here treats post-expansion AST. Pre-expansion macros are not part of $\llbracket P \rrbracket$.
- **Hooks** preserve `@on_load`, `@on_save`, `@on_export`, and `@on_compile` for structural inspection and re-emission. Hosts stage their reports and checks before accepting the corresponding operation. [Lifecycle hooks](../../reference/directives.md#lifecycle-hooks)

## See also

- [Reference: declarations](../../reference/declarations.md)
- [Patterns and events](./05-patterns.md) for the voice body's interpretation.
- [Effect monad](./07-effects.md) for the improv-kernel and parameter-stream semantics.
- Implementation: [`crates/neume-dsl/src/schedule.rs`](https://github.com/neume-lang/neume/blob/main/crates/neume-dsl/src/schedule.rs).
