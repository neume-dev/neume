; neume DSL syntax highlighting queries.

[
  "theory" "bus" "voice" "section" "improv" "kernel" "lens"
  "let" "import" "export" "as" "on" "bars" "voices" "strategy"
  "seed" "device" "osc" "cv"
] @keyword

(directive_name) @attribute

[
  "|>" ">>" "||"
  "+" "-" "*" "/"
  "="
  ".." "@" ":" "."
] @operator

(bus_decl     name: (identifier) @type)
(voice_decl   name: (identifier) @function)
(section_decl name: (string)     @function)
(improv_decl  voices: (identifier) @function)
(lens_decl    name: (identifier) @function)
(theory_decl  axis: (identifier) @type.builtin)
(let_decl     name: (identifier) @function)

(call_expr  func: (identifier) @function.call)
(field_expr field: (identifier) @property)
(kwarg      key:   (identifier) @variable.parameter)

(pitch_atom)    @constant.builtin
(symbol)        @constant
(string)        @string
(mini_string)   @string.special
(integer)       @number
(float)         @number
(fraction)      @number

(line_comment)  @comment
(block_comment) @comment
