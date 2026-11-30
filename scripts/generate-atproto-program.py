#!/usr/bin/env python3
"""Generate the checked AT Protocol schemas and exhaustive codecs for the Neume AST."""

from __future__ import annotations

import argparse
import json
import re
from dataclasses import dataclass
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
CRATE = ROOT / "crates/neume-atproto"
PREFIX = "org.neumelang.program."
MAX_STRING_BYTES = 4 * 1024 * 1024
FILES = (
    ("crates/neume-dsl/src/ast.rs", "neume_dsl::ast"),
    ("crates/neume-dsl/src/objective_solve.rs", "neume_dsl::objective_solve"),
    ("crates/neume-dsl/src/mini.rs", "neume_dsl::mini"),
    ("crates/neume-solve/src/plan.rs", "neume_solve"),
)
SMALL_INT_RANGES = {
    "u8": (0, 255),
    "u16": (0, 65535),
    "u32": (0, 4294967295),
    "i32": (-2147483648, 2147483647),
}
DECIMALS = {
    "i64": (20, "Signed 64-bit integer in canonical decimal notation."),
    "u64": (20, "Unsigned 64-bit integer in canonical decimal notation."),
    "usize": (20, "Unsigned integer in canonical decimal notation."),
    "f32": (64, "Finite binary32 value as a canonical decimal string that round-trips exactly."),
    "f64": (350, "Finite binary64 value as a canonical decimal string that round-trips exactly."),
}
TUPLES = {
    ("GisWalkValue", "u64"): ("walkStep", ("delta", "weight")),
    ("u32", "u32"): ("fractionDuration", ("numerator", "denominator")),
    ("u8", "u8"): ("noteRange", ("low", "high")),
}
POSITIONAL_NAMES = {
    ("Stmt", "UseDecl"): ("import",),
    ("BusBody", "Target"): ("target",),
    ("BusBody", "Projection"): ("expression",),
    ("GisWalkValue", "Coordinates"): ("coordinates",),
    ("PortKind", "Custom"): ("name",),
    ("MiniNode", "Group"): ("children",),
    ("MiniNode", "Repeat"): ("child", "count"),
    ("MiniNode", "Slow"): ("child", "divisor"),
    ("MiniNode", "Elongate"): ("child", "weight"),
}


@dataclass(frozen=True)
class Type:
    name: str
    args: tuple[Type, ...] = ()

    def rust(self) -> str:
        if self.name == "tuple":
            return "(" + ", ".join(arg.rust() for arg in self.args) + ")"
        if self.args:
            return f"{self.name}<{', '.join(arg.rust() for arg in self.args)}>"
        return self.name


@dataclass(frozen=True)
class Shape:
    name: str
    kind: str
    fields: tuple[tuple[str, Type], ...]


@dataclass(frozen=True)
class Definition:
    name: str
    variants: tuple[Shape, ...]
    is_enum: bool = False


class Tokens:
    def __init__(self, source: str):
        self.remaining = iter(re.findall(r"::|\w+|[^\s]", source))
        self.current = next(self.remaining, None)

    def pop(self, expected: str | None = None) -> str:
        token = self.current
        if token is None or expected is not None and expected != token:
            raise ValueError(f"expected {expected or 'token'}, found {token}")
        self.current = next(self.remaining, None)
        return token

    def skip(self, text: str) -> bool:
        if self.current != text:
            return False
        self.pop(text)
        return True

    def group(self, opening, closing, parse):
        self.pop(opening)
        items = []
        while self.current != closing:
            items.append(parse())
            if not self.skip(","):
                break
        self.pop(closing)
        return tuple(items)

    def kind(self):
        if self.current == "(":
            return Type("tuple", self.group("(", ")", self.kind))
        name = self.pop()
        while self.skip("::"):
            name = self.pop()
        return Type(name, self.group("<", ">", self.kind) if self.current == "<" else ())

    def named_field(self):
        self.skip("pub")
        name = self.pop()
        self.pop(":")
        return name, self.kind()

    def shape(self, name, positional_names):
        if self.current == "{":
            return Shape(name, "named", self.group("{", "}", self.named_field))
        if self.current == "(":
            def positional():
                self.skip("pub")
                return self.kind()

            fields = self.group("(", ")", positional)
            names = positional_names or ("value",)
            return Shape(name, "tuple", tuple(zip(names, fields, strict=True)))
        return Shape(name, "unit", ())

    def enum(self, name):
        def variant():
            variant_name = self.pop()
            return self.shape(variant_name, POSITIONAL_NAMES.get((name, variant_name)))

        return Definition(name, self.group("{", "}", variant), is_enum=True)


def read_types():
    types = {}
    modules = {"PortKind": "neume_dsl"}
    for path, module in FILES:
        source = (ROOT / path).read_text(encoding="utf-8")
        source = re.sub(r"^\s*(?://.*|#\[.*\])$", "", source, flags=re.MULTILINE)
        for match in re.finditer(r"^pub (struct|enum) (\w+)\s*", source, re.MULTILINE):
            declaration, name = match.groups()
            if name in types:
                raise ValueError(f"ambiguous Rust type {name}")
            types[name] = declaration, source[match.end():]
            modules[name] = module
    sources = (ROOT / "crates/neume-bus/src/port.rs").read_text(encoding="utf-8")
    port_decls = sources.split("define_port_kinds! {", 1)[1].split("\n}", 1)[0]
    builtin_ports = re.findall(r"^\s+(\w+) => \(", port_decls, re.MULTILINE)
    if not builtin_ports:
        raise ValueError("PortKind declaration was not found")
    ports = [Shape(port, "unit", ()) for port in builtin_ports]
    ports.append(Shape("Custom", "tuple", (("name", Type("String")),)))
    def read(name):
        if name == "PortKind":
            return Definition(name, tuple(ports), is_enum=True)
        declaration, source = types[name]
        tokens = Tokens(source)
        if declaration == "enum":
            return tokens.enum(name)
        return Definition(name, (tokens.shape(name, None),))

    return read, modules


def camel(name: str) -> str:
    if "_" in name:
        first, *rest = name.split("_")
        return first + "".join(part[:1].upper() + part[1:] for part in rest)
    return name[:1].lower() + name[1:]


def location(name: str) -> str:
    return {"Stmt": "statement", "Expr": "expression"}.get(name, "defs")


def qualified(name: str, definition: str) -> str:
    return f"{PREFIX}{location(name)}#{definition}"


def reference(ref: str) -> dict:
    return {"type": "ref", "ref": ref}


def object_type(fields: list[tuple[str, Type]], schema) -> dict:
    return {
        "type": "object",
        "required": [name for name, ty in fields if ty.name != "Option"],
        "properties": {name: schema(ty) for name, ty in fields},
    }


def generate():
    known, modules = read_types()
    visited = set()
    seen_tuples = set()
    docs = {name: {} for name in ("defs", "statement", "expression")}
    rust = []

    def schema(ty: Type):
        name = ty.name
        if name in ("Box", "Option") and len(ty.args) == 1:
            return schema(ty.args[0])
        if name == "Vec" and len(ty.args) == 1:
            return {"type": "array", "items": schema(ty.args[0])}
        if name == "tuple":
            key = tuple(arg.name for arg in ty.args)
            title, fields = TUPLES[key]
            if key not in seen_tuples:
                seen_tuples.add(key)
                docs["defs"][title] = object_type(list(zip(fields, ty.args, strict=True)), schema)
                rust.append(f'wire_pair!({ty.args[0].rust()}, {ty.args[1].rust()}, "{fields[0]}", "{fields[1]}");')
            return reference(qualified("Program", title))
        if ty.args:
            raise ValueError(f"unsupported Rust type {ty}")
        if name in SMALL_INT_RANGES:
            low, high = SMALL_INT_RANGES[name]
            return {"type": "integer", "minimum": low, "maximum": high}
        if name in DECIMALS:
            length, description = DECIMALS[name]
            return {"type": "string", "maxLength": length, "description": description}
        if name == "String":
            return {"type": "string", "maxLength": MAX_STRING_BYTES}
        if name == "bool":
            return {"type": "boolean"}
        visit(name)
        return reference(qualified(name, camel(name)))

    def visitor_fields(shape, definition):
        fields = [(camel(name), Type("Option", (ty,)) if ty == Type("Span") else ty)
                  for name, ty in shape.fields]
        if definition == "Expr" and shape.name == "MiniString":
            fields = [(name, Type("Option", (ty,))) if name == "source" else (name, ty)
                      for name, ty in fields]
            fields.append(("tree", Type("MiniNode")))
        if definition == "MiniNode":
            fields = [(name, Type("Option", (ty,))) if name == "byte" else (name, ty)
                      for name, ty in fields]
        return fields

    def rust_fields(shape):
        pairs = []
        for index, (field, ty) in enumerate(shape.fields):
            binding = field if shape.kind == "named" else f"field{index}"
            pairs.append(f'{binding}: "{camel(field)}"')
        return ", ".join(pairs)

    def visit(name):
        if name in visited:
            return
        visited.add(name)
        definition = known(name)
        target = docs[location(name)]
        if not definition.is_enum:
            shape, = definition.variants
            target[camel(name)] = object_type(visitor_fields(shape, name), schema)
            presence = "optional_span" if name == "Span" else "required"
            rust.append(f"wire_struct!({name}, {shape.kind}, {presence}, {{{rust_fields(shape)}}});")
            return
        refs = []
        cases = []
        keys = set()
        for shape in definition.variants:
            key = camel(shape.name) if name in ("Stmt", "Expr") else camel(name + shape.name)
            if key in keys:
                raise ValueError(f"duplicate Lexicon definition {key}")
            keys.add(key)
            discriminator = qualified(name, key)
            refs.append(discriminator)
            target[key] = object_type(visitor_fields(shape, name), schema)
            if name == "Expr" and shape.name == "MiniString":
                projection = "mini"
            elif name == "MiniNode" and shape.name in ("Token", "Hole"):
                projection = "mini_leaf"
            else:
                projection = "plain"
            cases.append(f'    {shape.name}, {shape.kind}, {projection}, "{discriminator}", {{{rust_fields(shape)}}},')
        target[camel(name)] = {
            "type": "object",
            "required": ["node"],
            "properties": {"node": {"type": "union", "refs": refs}},
        }
        rust.append(f"wire_enum!({name} {{\n" + "\n".join(cases) + "\n});")

    visit("Program")
    docs["defs"]["program"]["description"] = (
        "A Neume syntax tree with statements in source order and exact byte ranges where present."
    )
    docs["statement"]["stmt"]["description"] = "A statement with a discriminated variant in node."
    docs["expression"]["expr"]["description"] = "An expression with a discriminated variant in node."
    docs["defs"]["span"]["description"] = "Optional half-open byte range in the original source."
    mini = docs["expression"]["miniString"]["properties"]
    mini["source"]["description"] = "Optional spelling. Used when it parses to the same mini-notation tree."
    mini["tree"]["description"] = "The parsed mini-notation tree. Its root is a group."
    for leaf in ("miniNodeToken", "miniNodeHole"):
        docs["defs"][leaf]["properties"]["byte"]["description"] = "Optional byte offset in the original literal."
    descriptions = {
        "defs": "Neume program structure, source ranges, and shared model types.",
        "statement": "Statement nodes in a Neume program.",
        "expression": "Expression nodes in a Neume program.",
    }
    files = {}
    for doc_name, definitions in docs.items():
        doc = {
            "lexicon": 1,
            "id": PREFIX + doc_name,
            "description": descriptions[doc_name],
            "defs": dict(sorted(definitions.items())),
        }
        files[CRATE / "lexicons" / f"{PREFIX}{doc_name}.json"] = json.dumps(doc, indent=2) + "\n"
    imports = {}
    for name in sorted(visited):
        imports.setdefault(modules[name], []).append(name)
    uses = []
    for module, names in sorted(imports.items()):
        symbols = names[0] if len(names) == 1 else "{" + ", ".join(names) + "}"
        uses.append(f"use {module}::{symbols};")
    files[CRATE / "src/program_generated.rs"] = "\n\n".join((
        "// Generated by scripts/generate-atproto-program.py.", "\n".join(uses), *rust
    )) + "\n"
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="report files that need regeneration")
    args = parser.parse_args()
    files = generate()
    if args.check:
        stale = [path.relative_to(ROOT) for path, expected in files.items()
                 if not path.exists() or path.read_text(encoding="utf-8") != expected]
        if stale:
            parser.exit(1, "regenerate with scripts/generate-atproto-program.py: "
                        + ", ".join(map(str, stale)) + "\n")
    else:
        for path, contents in files.items():
            path.write_text(contents, encoding="utf-8")


if __name__ == "__main__":
    main()
