//! Finding, loading and checking module files.
use crate::ast::{Stmt, StmtKind};
use crate::error::Error;
use crate::parser::parse;
use std::path::{Path, PathBuf};

pub fn resolve(path: &[String], from: &Path, root: &Path, line: usize) -> Result<PathBuf, Error> {
    let mut relative: PathBuf = path.iter().collect();
    relative.set_extension("ens");
    for base in [from, root] {
        let candidate = base.join(&relative);
        if candidate.is_file() {
            return candidate.canonicalize().map_err(|e| Error::new(line, format!("Can't open module: {e}")));
        }
    }
    Err(Error::new(line, format!("Can't find the module '{}'", path.join(".")))
        .hint(format!("Create the file {}", relative.display())))
}

pub fn read(path: &Path) -> Result<Vec<Stmt>, Error> {
    let name = display_name(path);
    let source = std::fs::read_to_string(path)
        .map_err(|e| Error::new(1, format!("Can't read this file: {e}")).in_file(&name))?;
    parse(&source).map_err(|e| e.in_file(&name))
}

pub fn display_name(path: &Path) -> String {
    let cwd = std::env::current_dir().and_then(|d| d.canonicalize()).ok();
    let shown = cwd.and_then(|d| path.strip_prefix(d).ok().map(Path::to_path_buf));
    let text = shown.unwrap_or_else(|| path.to_path_buf()).display().to_string();
    text.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(text)
}

pub fn cycle_error(stack: &[PathBuf], again: &Path, line: usize) -> Error {
    let mut chain: Vec<String> = stack.iter().skip_while(|p| p.as_path() != again).map(|p| display_name(p)).collect();
    chain.push(display_name(again));
    Error::new(line, format!("Circular import: {}", chain.join(" -> ")))
        .hint("Move the shared code into a third file that both can import")
}

pub fn check(file: &Path, root: &Path, stack: &mut Vec<PathBuf>, done: &mut Vec<PathBuf>) -> Result<(), Error> {
    let program = read(file)?;
    stack.push(file.to_path_buf());
    check_block(&program, file, root, stack, done)?;
    stack.pop();
    done.push(file.to_path_buf());
    Ok(())
}

fn check_block(block: &[Stmt], file: &Path, root: &Path, stack: &mut Vec<PathBuf>, done: &mut Vec<PathBuf>) -> Result<(), Error> {
    let name = display_name(file);
    for s in block {
        let mut inner: Vec<&[Stmt]> = Vec::new();
        match &s.kind {
            StmtKind::Import { path, .. } => {
                let from = file.parent().unwrap_or(root);
                let target = resolve(path, from, root, s.line).map_err(|e| e.in_file(&name))?;
                if stack.contains(&target) { return Err(cycle_error(stack, &target, s.line).in_file(&name)); }
                if !done.contains(&target) { check(&target, root, stack, done)?; }
            }
            StmtKind::If { arms, otherwise } => { inner.extend(arms.iter().map(|a| a.1.as_slice())); inner.push(otherwise); }
            StmtKind::Repeat(_, b) | StmtKind::While(_, b) | StmtKind::For(_, _, b) => inner.push(b),
            StmtKind::Function(f) => inner.push(&f.body),
            _ => {}
        }
        for b in inner { check_block(b, file, root, stack, done)?; }
    }
    Ok(())
}
