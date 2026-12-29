# Ensios+ 0.1

A small, beginner-friendly programming language written in Rust.

## Get Ensios+

The complete source code is in this repository. GitHub also automatically
provides **Source code (zip)** and **Source code (tar.gz)** archives for each
published release.

When a version tag such as `v0.1.0` is pushed, GitHub Actions tests and builds
the project for 64-bit Windows and Linux, then publishes both executables as
release assets. Until the first release is published, build from source:

1. Install Rust from https://rustup.rs.
2. Clone this repository.
3. Run `cargo test --release`.
4. Run `cargo build --release`.

The executable is created at `target/release/ensios.exe` on Windows or
`target/release/ensios` on Linux.

## Run it

```text
ensios run examples/hello.ens
ensios repl
ensios new MyProject
ensios run MyProject
```

## Commands

| Command | What it does |
|---|---|
| `ensios run [file or folder]` | Runs a file, or a folder's `main.ens` |
| `ensios check [file or folder]` | Finds syntax and import errors without running |
| `ensios new <name>` | Creates a starter project |
| `ensios repl` | Interactive prompt (a blank line ends a block) |
| `ensios --version` | Shows the version |

## The language

```ens
say "Hello"
let name = "Ali"
const limit = 10
name = "Sara"

if limit > 5:
    say "big"
else if limit == 5:
    say "five"
else:
    say "small"

repeat 3:
    say "hi"

for n in range(1, 4):
    say n

let i = 0
while i < 3:
    i += 1

function add(a, b):
    return a + b

let list = [1, 2, 3]
list.add(4)
list.pop()
let person = {"name": "Ali"}
person["age"] = 20
say person.keys()

let answer = ask("Your name? ")
```

- Values: integers, floats, strings, `true`/`false`, `none`, lists, dictionaries.
- Operators: `+ - * / // % == != < > <= >= and or not in`.
- Built-ins: `len`, `str`, `int`, `float`, `type`, `ask`, `range`.
- Dictionary keys are stored as text. `remove(key)` deletes one.

## Imports

`import config` loads `config.ens`. `import modules.tools as t` loads
`modules/tools.ens`. Ensios+ looks next to the importing file first, then in
the project folder. Use `module.name` to reach what it defines. Circular imports
are reported as errors.

## Code layout

`src/lexer.rs` tokenizes source, `src/parser.rs` builds the syntax tree,
and `src/interpreter.rs` runs it. Supporting modules include `ast.rs`,
`modules.rs`, `builtins.rs`, `value.rs`, `repl.rs`, and `main.rs`.
Integration tests are in `tests/language.rs`.

## Roadmap

| Version | Planned features |
|---|---|
| 0.2 | Standard library, file operations, package manager, formatter, build and test commands |
| 0.3 | Networking, databases, automation, async |
| 0.4 | GUI and web |
| 0.5–0.6 | PyTorch, neural networks, tokenizers, LLM training |
| 0.7–0.8 | Games, media, Android, debugger, editor support |
| 1.0 | Installer, uninstaller and updates |

Not yet in 0.1: classes, enums, tuples, `try` error handling, type annotations
and generics.
