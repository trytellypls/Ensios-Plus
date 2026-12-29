//! Interactive prompt.
use crate::interpreter::Interpreter;
use std::io::{self, Write};
use std::path::Path;

pub fn start() -> Result<(), String> {
    let root = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut vm = Interpreter::new(&root, "<repl>");
    println!("Ensios+ 0.1 — type code, leave a blank line to run a block, or type exit.");
    let stdin = io::stdin();
    let mut block = String::new();
    loop {
        print!("{}", if block.is_empty() { "ensios> " } else { ".....> " });
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        if stdin.read_line(&mut line).map_err(|e| e.to_string())? == 0 { break; }
        if block.is_empty() && matches!(line.trim(), "exit" | "quit") { break; }
        if line.trim().is_empty() {
            if !block.trim().is_empty() {
                if let Err(e) = vm.run_source(&block, Path::new(".")) { eprintln!("{e}"); }
                block.clear();
            }
        } else {
            block.push_str(&line);
        }
    }
    if !block.trim().is_empty() {
        if let Err(e) = vm.run_source(&block, Path::new(".")) { eprintln!("{e}"); }
    }
    Ok(())
}
