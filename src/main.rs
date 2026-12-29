//! The `ensios` command line.
mod ast;
mod builtins;
mod error;
mod interpreter;
mod lexer;
mod modules;
mod parser;
mod repl;
mod value;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "Ensios+ programming language

Usage:
  ensios run [file.ens | folder]    Run a file, or a project's main.ens
  ensios check [file.ens | folder]  Find syntax and import errors without running
  ensios new <name>                 Create a new project
  ensios repl                       Start the interactive prompt
  ensios --version                  Show the version";

fn entry(target: Option<&str>) -> Result<PathBuf, String> {
    let mut path = PathBuf::from(target.unwrap_or("."));
    if path.is_dir() {
        path = path.join("main.ens");
    }
    path.canonicalize().map_err(|_| format!("Can't find the file {}", path.display()))
}

fn new_project(name: &str) -> Result<(), String> {
    let dir = Path::new(name);
    if dir.exists() {
        return Err(format!("'{name}' already exists"));
    }
    let files = [
        ("main.ens", "import config\n\nsay \"Welcome to \" + config.name + \"!\"\nsay \"Your environment is ready!\"\n"),
        ("config.ens", "const name = \"Ensios+\"\n"),
        ("README.md", "# My Ensios+ project\n\nRun it with: `ensios run`\n"),
    ];
    let io = |e: std::io::Error| format!("Couldn't create the project: {e}");
    std::fs::create_dir_all(dir).map_err(io)?;
    for (file, text) in files {
        std::fs::write(dir.join(file), text).map_err(io)?;
    }
    println!("Created {name}. Run it with: ensios run {name}");
    Ok(())
}

fn command(args: &[String]) -> Result<(), String> {
    let target = args.get(1).map(String::as_str);
    let too_many = args.len() > 2;
    match args.first().map(String::as_str) {
        _ if too_many => return Err(format!("Too many arguments\n\n{HELP}")),
        None | Some("repl") => repl::start(),
        Some("--version" | "-V") => println!("Ensios+ {}", env!("CARGO_PKG_VERSION")),
        Some("--help" | "-h" | "help") => println!("{HELP}"),
        Some("new") => new_project(target.ok_or("Give the project a name: ensios new MyProject")?)?,
        Some("run") => {
            let file = entry(target)?;
            let root = file.parent().unwrap_or(Path::new("."));
            interpreter::Interpreter::new(root, &modules::display_name(&file))
                .run_file(&file)
                .map_err(|e| e.to_string())?;
        }
        Some("check") => {
            let file = entry(target)?;
            let root = file.parent().unwrap_or(Path::new("."));
            let mut done = Vec::new();
            modules::check(&file, root, &mut Vec::new(), &mut done).map_err(|e| e.to_string())?;
            println!("No syntax or import errors in {} file(s)", done.len());
        }
        Some(other) => return Err(format!("Unknown command '{other}'\n\n{HELP}")),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worker = std::thread::Builder::new().stack_size(256 * 1024 * 1024).spawn(move || {
        match command(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("{message}");
                ExitCode::FAILURE
            }
        }
    });
    match worker.map(|w| w.join()) {
        Ok(Ok(code)) => code,
        _ => ExitCode::FAILURE,
    }
}
