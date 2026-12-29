# Ensios+ 0.1

A small, beginner-friendly programming language written in Rust.

## Run it on Windows

Unzip, open a terminal in this folder, and run (no install needed):

```
.\ensios.exe run examples\hello.ens
.\ensios.exe repl
.\ensios.exe new MyProject
.\ensios.exe run MyProject
```

`ensios.exe` is for 64-bit Windows. It is not code-signed, so Windows may warn
you before running it. To rebuild it yourself, install Rust from
https://rustup.rs and double-click `build.bat`.

## Run it on Linux

A ready-built x86-64 program (made on Ubuntu 24.04) is in `bin/`:

```
chmod +x bin/ensios
./bin/ensios run examples/hello.ens
```

To build from source: `cargo test --release && cargo build --release`.

## Commands

| Command | What it does |
|---|---|
| `ensios run [file or folder]` | Runs a file, or a folder's `main.ens` |
| `ensios check [file or folder]` | Finds syntax and import errors without running |
| `ensios new <name>` | Creates a starter project |
| `ensios repl` | Interactive prompt (a blank line ends a block) |
| `ensios --version` | Shows the version |

## The language

```
say "Hello"                  # print
let name = "Ali"             # variable
const limit = 10             # constant
name = "Sara"                # change a variable

if limit > 5:
    say "big"
else if limit == 5:
    say "five"
else:
    say "small"

repeat 3:
    say "hi"

for n in range(1, 4):        # 1, 2, 3
    say n

let i = 0
while i < 3:                 # break and continue work in all loops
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
- Operators: `+ - * / // % == != < > <= >= and or not in`
- Built-ins: `len`, `str`, `int`, `float`, `type`, `ask`, `range`
- Dictionary keys are stored as text. `remove(key)` deletes one.

## Imports

`import config` loads `config.ens`. `import modules.tools as t` loads
`modules/tools.ens`. Ensios+ looks next to the importing file first, then in
the project folder. Use `module.name` to reach what it defines. Circular imports
are reported as errors.

## Limits of 0.1

- Functions can call each other 1000 levels deep.
- Memory used by functions stored inside their own scope is freed only when the program ends.
- `ensios.exe` was tested under Wine on Linux, not yet on a real Windows PC.

## Not built yet

| Version | Features |
|---|---|
| 0.2 | Standard library, file operations, package manager, formatter, `build`, `test` |
| 0.3 | Networking, databases, automation, async |
| 0.4 | GUI and web |
| 0.5 - 0.6 | PyTorch, neural networks, tokenizers, LLM training |
| 0.7 - 0.8 | Games, media, Android, debugger, editor support |
| 1.0 | Installer (`Ensios-Setup.exe`), uninstaller, updates |

Also not in 0.1: classes, enums, tuples, error handling (`try`), type
annotations and generics.

## Code layout

`lexer.rs` -> `parser.rs` (builds `ast.rs`) -> `interpreter.rs`, with
`modules.rs` (imports), `builtins.rs`, `value.rs`, `repl.rs` and `main.rs` in
`src/`. The lexer and parser are written by hand with no third-party crates, so
error messages stay under our control and the project builds offline.
