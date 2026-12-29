//! End-to-end tests: each one runs the real ensios program.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
fn ensios(name: &str, command: &str, files: &[(&str, &str)]) -> (bool, String, String) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file); std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_ensios")).arg(command).arg(&dir).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.success(), text(&out.stdout), text(&out.stderr))
}
fn prints(name: &str, source: &str, expected: &str) {
    let (ok, out, err) = ensios(name, "run", &[("main.ens", source)]);
    assert!(ok, "{err}"); assert_eq!(out, expected);
}
fn fails(name: &str, source: &str, expected: &str) {
    let (ok, _, err) = ensios(name, "run", &[("main.ens", source)]);
    assert!(!ok, "program should have failed"); assert!(err.contains(expected), "got: {err}");
}
#[test]
fn basics() {
    prints("basics", "say \"Hello World!\"\nlet name = \"Ensios+\"\nlet age = 13\nif age >= 13:\n    say \"Welcome!\"\nrepeat 2:\n    say \"Hello!\"\nfunction greet(name):\n    say \"Hello \" + name\ngreet(\"Developer\")\n",
        "Hello World!\nWelcome!\nHello!\nHello!\nHello Developer\n");
}
#[test]
fn arithmetic() {
    prints("arithmetic", "say 2 + 3 * 4\nsay (2 + 3) * 4\nsay 7 / 2\nsay -7 // 2\nsay -7 % 2\nsay \"age \" + 13\nsay not 1 == 2\n",
        "14\n20\n3.5\n-4\n1\nage 13\ntrue\n");
}
#[test]
fn loops_and_collections() {
    prints("collections", "let total = 0\nfor n in range(1, 10):\n    if n == 3:\n        continue\n    else if n == 6:\n        break\n    total += n\nsay total\nlet items = [1,\n    2]\nitems.add(3)\nitems[0] = 10\nsay items\nsay len(items)\nlet d = {\"a\": 1}\nd[\"b\"] = 2\nd[\"a\"] += 5\nsay d\nsay d.keys()\nsay \"b\" in d\nlet i = 0\nwhile i < 3:\n    i += 1\nsay i\n",
        "12\n[10, 2, 3]\n3\n{\"a\": 6, \"b\": 2}\n[\"a\", \"b\"]\ntrue\n3\n");
}
#[test]
fn functions_recursion_and_closures() {
    prints("functions", "function fact(n):\n    if n <= 1:\n        return 1\n    return n * fact(n - 1)\nsay fact(10)\nfunction counter():\n    let n = 0\n    function next():\n        n += 1\n        return n\n    return next\nlet c = counter()\nc()\nsay c()\n", "3628800\n2\n");
}
#[test]
fn nested_and_relative_imports() {
    let files = [("main.ens", "import modules.math as m\nimport config\nsay m.double(config.value)\n"), ("config.ens", "const value = 21\n"), ("modules/math.ens", "import helper\nfunction double(x):\n    return helper.times(x, 2)\n"), ("modules/helper.ens", "function times(a, b):\n    return a * b\n")];
    let (ok, out, err) = ensios("imports", "run", &files); assert!(ok, "{err}"); assert_eq!(out, "42\n");
    let (ok, out, err) = ensios("imports_check", "check", &files); assert!(ok, "{err}"); assert!(out.contains("4 file(s)"), "{out}");
}
#[test]
fn circular_imports_are_reported() {
    let files = [("main.ens", "import a\n"), ("a.ens", "import b\n"), ("b.ens", "import a\n")];
    for command in ["run", "check"] { let (ok, _, err) = ensios(&format!("cycle_{command}"), command, &files); assert!(!ok); assert!(err.contains("Circular import"), "{err}"); }
}
#[test]
fn errors_name_the_module_file_and_line() {
    let files = [("main.ens", "import a\na.go()\n"), ("a.ens", "function go():\n    say 1 / 0\n")];
    let (ok, _, err) = ensios("module_error", "run", &files); assert!(!ok); assert!(err.contains("a.ens on line 2: Can't divide by zero"), "{err}");
}
#[test]
fn friendly_errors() {
    fails("typo", "let name = 1\nsay nmae\n", "Did you mean 'name'?");
    fails("constant", "const a = 1\na = 2\n", "is a constant");
    fails("missing_module", "import nothing\n", "Can't find the module");
    fails("indent", "if true:\nsay 1\n", "Expected an indented block");
    fails("quote", "say \"oops\n", "closing quote");
    fails("range_error", "say [1][5]\n", "outside");
    fails("endless", "function f():\n    f()\nf()\n", "too many times");
    fails("overflow", "say 9223372036854775807 + 1\n", "too large");
    fails("deep", &format!("say {}1{}\n", "(".repeat(5000), ")".repeat(5000)), "nested too deeply");
}
#[test]
fn repl_keeps_state_and_recovers_from_errors() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ensios")).arg("repl").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"let x = 20\nsay y\nfunction f(a):\n    return a + x\n\nf(22)\nexit\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("42"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("I don't know what 'y' is"));
}