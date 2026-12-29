//! Runs the syntax tree.
use crate::ast::*;
use crate::builtins;
use crate::error::Error;
use crate::modules;
use crate::value::{Env, Scope, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MAX_CALLS: usize = 1000;
const MAX_TEXT: usize = 100_000_000;

enum Flow { Normal, Break, Continue, Return(Value) }

pub struct Interpreter {
    root: PathBuf,
    dir: PathBuf,
    file: Rc<str>,
    loading: Vec<PathBuf>,
    loaded: HashMap<PathBuf, Scope>,
    calls: usize,
}
fn fail<T>(line: usize, message: impl Into<String>) -> Result<T, Error> { Err(Error::new(line, message)) }

fn suggest(word: &str, known: impl Iterator<Item = String>) -> Option<String> {
    fn distance(a: &str, b: &str) -> usize {
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.chars().enumerate() {
            let mut diagonal = row[0]; row[0] = i + 1;
            for (j, y) in b.iter().enumerate() {
                let cost = diagonal + usize::from(x != *y);
                diagonal = row[j + 1]; row[j + 1] = cost.min(row[j] + 1).min(diagonal + 1);
            }
        }
        row[b.len()]
    }
    known.map(|k| (distance(word, &k), k)).filter(|(d, _)| *d <= 2 && *d < word.chars().count()).min().map(|(_, k)| k)
}
fn find(scope: &Scope, name: &str) -> Option<Scope> {
    let env = scope.borrow();
    if env.vars.contains_key(name) { Some(scope.clone()) } else { env.parent.as_ref().and_then(|p| find(p, name)) }
}
fn visible(scope: &Scope, out: &mut Vec<String>) {
    let env = scope.borrow(); out.extend(env.vars.keys().cloned());
    if let Some(p) = &env.parent { visible(p, out); }
}
fn unknown(scope: &Scope, name: &str, line: usize) -> Error {
    let mut names: Vec<String> = builtins::NAMES.iter().map(|s| s.to_string()).collect();
    visible(scope, &mut names);
    let e = Error::new(line, format!("I don't know what '{name}' is"));
    match suggest(name, names.into_iter()) {
        Some(s) => e.hint(format!("Did you mean '{s}'?")),
        None => e.hint(format!("Create it first with: let {name} = ...")),
    }
}
fn position(index: &Value, len: usize, line: usize) -> Result<usize, Error> {
    let Value::Int(i) = index else { return fail(line, format!("A position must be an integer, not a {}", index.kind())); };
    let real = if *i < 0 { i + len as i64 } else { *i };
    if real < 0 || real >= len as i64 { return fail(line, format!("Position {i} is outside the {len} item(s) available")); }
    Ok(real as usize)
}
fn binary(op: &str, a: Value, b: Value, line: usize) -> Result<Value, Error> {
    use Value::*;
    match op {
        "==" => return Ok(Bool(a.equals(&b))),
        "!=" => return Ok(Bool(!a.equals(&b))),
        "in" => return match &b {
            List(l) => Ok(Bool(l.borrow().iter().any(|v| v.equals(&a)))),
            Dict(d) => Ok(Bool(d.borrow().contains_key(&a.show()))),
            Str(s) => Ok(Bool(s.contains(&a.show()))),
            _ => fail(line, format!("Can't look inside a {}", b.kind())),
        },
        _ => {}
    }
    let mismatch = || Error::new(line, format!("Can't use '{op}' between a {} and a {}", a.kind(), b.kind()));
    if let ("<" | ">" | "<=" | ">=", Str(x), Str(y)) = (op, &a, &b) {
        return Ok(Bool(match op { "<" => x < y, ">" => x > y, "<=" => x <= y, _ => x >= y }));
    }
    match (op, &a, &b) {
        ("+", Str(_), _) | ("+", _, Str(_)) => {
            let text = a.show() + &b.show();
            if text.len() > MAX_TEXT { return fail(line, "This text is too large"); }
            return Ok(Value::str(text));
        }
        ("*", Str(s), Int(n)) => {
            let n = (*n).max(0) as usize;
            if s.len().saturating_mul(n) > MAX_TEXT { return fail(line, "This text is too large"); }
            return Ok(Value::str(s.repeat(n)));
        }
        ("+", List(x), List(y)) => {
            let mut items = x.borrow().clone(); items.extend(y.borrow().iter().cloned());
            return Ok(Value::list(items));
        }
        _ => {}
    }
    if let (Int(x), Int(y)) = (&a, &b) {
        let (x, y) = (*x, *y);
        if matches!(op, "/" | "//" | "%") && y == 0 { return fail(line, "Can't divide by zero"); }
        let result = match op {
            "+" => x.checked_add(y), "-" => x.checked_sub(y), "*" => x.checked_mul(y),
            "/" => return Ok(Float(x as f64 / y as f64)),
            "//" => x.checked_div(y).map(|q| if x % y != 0 && (x < 0) != (y < 0) { q - 1 } else { q }),
            "%" => x.checked_rem(y).map(|r| if r != 0 && (r < 0) != (y < 0) { r + y } else { r }),
            "<" => return Ok(Bool(x < y)), ">" => return Ok(Bool(x > y)),
            "<=" => return Ok(Bool(x <= y)), ">=" => return Ok(Bool(x >= y)),
            _ => return Err(mismatch()),
        };
        return result.map(Int).ok_or_else(|| Error::new(line, "The number became too large"));
    }
    let number = |v: &Value| match v { Int(n) => Some(*n as f64), Float(n) => Some(*n), _ => Option::None };
    let (Some(x), Some(y)) = (number(&a), number(&b)) else { return Err(mismatch()) };
    if matches!(op, "/" | "//" | "%") && y == 0.0 { return fail(line, "Can't divide by zero"); }
    Ok(match op {
        "+" => Float(x + y), "-" => Float(x - y), "*" => Float(x * y), "/" => Float(x / y),
        "//" => Float((x / y).floor()), "%" => Float(x - y * (x / y).floor()),
        "<" => Bool(x < y), ">" => Bool(x > y), "<=" => Bool(x <= y), ">=" => Bool(x >= y),
        _ => return Err(mismatch()),
    })
}

impl Interpreter {
    pub fn new(root: &Path, file: &str) -> Self {
        Interpreter { root: root.to_path_buf(), dir: root.to_path_buf(), file: Rc::from(file), loading: Vec::new(), loaded: HashMap::new(), calls: 0 }
    }
    pub fn run_file(&mut self, path: &Path) -> Result<(), Error> {
        let program = modules::read(path)?; self.loading.push(path.to_path_buf());
        self.run(&program, &Env::new(None))
    }
    pub fn run(&mut self, program: &[Stmt], scope: &Scope) -> Result<(), Error> {
        self.block(program, scope).map(|_| ()).map_err(|e| e.in_file(&self.file))
    }
    pub fn run_interactive(&mut self, program: &[Stmt], scope: &Scope) -> Result<Option<Value>, Error> {
        if let [Stmt { kind: StmtKind::Expr(e), .. }] = program {
            let v = self.eval(e, scope).map_err(|e| e.in_file(&self.file))?;
            return Ok((!matches!(v, Value::None)).then_some(v));
        }
        self.run(program, scope).map(|_| None)
    }
    fn block(&mut self, block: &[Stmt], scope: &Scope) -> Result<Flow, Error> {
        for s in block { match self.statement(s, scope)? { Flow::Normal => {}, other => return Ok(other) } }
        Ok(Flow::Normal)
    }
    fn define(&self, scope: &Scope, name: &str, v: Value, constant: bool, line: usize) -> Result<(), Error> {
        if matches!(scope.borrow().vars.get(name), Some((_, true))) { return fail(line, format!("'{name}' is a constant and can't be changed")); }
        scope.borrow_mut().vars.insert(name.to_string(), (v, constant)); Ok(())
    }
    fn statement(&mut self, s: &Stmt, scope: &Scope) -> Result<Flow, Error> {
        let line = s.line;
        match &s.kind {
            StmtKind::Say(e) => {
                let v = self.eval(e, scope)?;
                if writeln!(std::io::stdout(), "{}", v.show()).is_err() { std::process::exit(0); }
            }
            StmtKind::Expr(e) => { self.eval(e, scope)?; }
            StmtKind::Let { name, value, constant } => { let v = self.eval(value, scope)?; self.define(scope, name, v, *constant, line)?; }
            StmtKind::Assign { target, op, value } => self.assign(target, op, value, scope, line)?,
            StmtKind::If { arms, otherwise } => {
                for (cond, body) in arms { if self.eval(cond, scope)?.truthy() { return self.block(body, scope); } }
                return self.block(otherwise, scope);
            }
            StmtKind::Repeat(count, body) => {
                let count = self.eval(count, scope)?;
                let Value::Int(n) = count else { return fail(line, format!("'repeat' needs a whole number, not a {}", count.kind())); };
                for _ in 0..n.max(0) {
                    match self.block(body, scope)? { Flow::Break => break, Flow::Return(v) => return Ok(Flow::Return(v)), _ => {} }
                }
            }
            StmtKind::While(cond, body) => {
                while self.eval(cond, scope)?.truthy() {
                    match self.block(body, scope)? { Flow::Break => break, Flow::Return(v) => return Ok(Flow::Return(v)), _ => {} }
                }
            }
            StmtKind::For(name, items, body) => {
                let items = self.eval(items, scope)?;
                let items: Vec<Value> = match &items {
                    Value::List(l) => l.borrow().clone(),
                    Value::Dict(d) => d.borrow().keys().map(Value::str).collect(),
                    Value::Str(t) => t.chars().map(|c| Value::str(c.to_string())).collect(),
                    _ => return fail(line, format!("Can't loop over a {}", items.kind())),
                };
                for item in items {
                    self.define(scope, name, item, false, line)?;
                    match self.block(body, scope)? { Flow::Break => break, Flow::Return(v) => return Ok(Flow::Return(v)), _ => {} }
                }
            }
            StmtKind::Function(f) => { let v = Value::Function(f.clone(), scope.clone(), self.file.clone()); self.define(scope, &f.name, v, false, line)?; }
            StmtKind::Return(e) => {
                let v = match e { Some(e) => self.eval(e, scope)?, None => Value::None };
                return Ok(Flow::Return(v));
            }
            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Import { path, alias } => {
                let module = self.import(path, line)?;
                let v = Value::Module(Rc::from(alias.as_str()), module);
                self.define(scope, alias, v, false, line)?;
            }
        }
        Ok(Flow::Normal)
    }
    fn import(&mut self, path: &[String], line: usize) -> Result<Scope, Error> {
        let file = modules::resolve(path, &self.dir, &self.root, line)?;
        if let Some(s) = self.loaded.get(&file) { return Ok(s.clone()); }
        if self.loading.contains(&file) { return Err(modules::cycle_error(&self.loading, &file, line)); }
        let program = modules::read(&file)?; let scope = Env::new(None);
        let old_dir = std::mem::replace(&mut self.dir, file.parent().unwrap_or(&self.root).into());
        let old_file = std::mem::replace(&mut self.file, modules::display_name(&file).into());
        self.loading.push(file.clone()); let result = self.run(&program, &scope);
        self.loading.pop(); self.dir = old_dir; self.file = old_file;
        result?; self.loaded.insert(file, scope.clone()); Ok(scope)
    }
    fn assign(&mut self, target: &Expr, op: &str, value: &Expr, scope: &Scope, line: usize) -> Result<(), Error> {
        let value = self.eval(value, scope)?;
        let combine = |old: Value, new: Value| match op { "=" => Ok(new), _ => binary(&op[..1], old, new, line) };
        match &target.kind {
            ExprKind::Name(name) => {
                let Some(owner) = find(scope, name) else { return Err(unknown(scope, name, line)) };
                let (old, constant) = owner.borrow().vars[name].clone();
                if constant { return fail(line, format!("'{name}' is a constant and can't be changed")); }
                let new = combine(old, value)?; owner.borrow_mut().vars.insert(name.clone(), (new, false));
            }
            ExprKind::Index(owner, index) => {
                let owner = self.eval(owner, scope)?; let index = self.eval(index, scope)?;
                match &owner {
                    Value::List(l) => {
                        let i = position(&index, l.borrow().len(), line)?; let old = l.borrow()[i].clone();
                        let new = combine(old, value)?; l.borrow_mut()[i] = new;
                    }
                    Value::Dict(d) => {
                        let key = index.show(); let old = d.borrow().get(&key).cloned();
                        let new = match old { Some(old) => combine(old, value)?, None if op == "=" => value, None => return fail(line, format!("There is no key '{key}'")) };
                        d.borrow_mut().insert(key, new);
                    }
                    _ => return fail(line, format!("Can't change items of a {}", owner.kind())),
                }
            }
            _ => return fail(line, "You can't assign a value to this"),
        }
        Ok(())
    }
    fn eval(&mut self, e: &Expr, scope: &Scope) -> Result<Value, Error> {
        let line = e.line;
        Ok(match &e.kind {
            ExprKind::Int(n) => Value::Int(*n), ExprKind::Float(n) => Value::Float(*n),
            ExprKind::Str(s) => Value::str(s), ExprKind::Bool(b) => Value::Bool(*b), ExprKind::None => Value::None,
            ExprKind::Name(name) => match find(scope, name) {
                Some(owner) => owner.borrow().vars[name].0.clone(),
                None => match builtins::NAMES.iter().find(|b| **b == name.as_str()) {
                    Some(b) => Value::Builtin(b), None => return Err(unknown(scope, name, line)),
                },
            },
            ExprKind::List(items) => { let mut out = Vec::with_capacity(items.len()); for i in items { out.push(self.eval(i, scope)?); } Value::list(out) }
            ExprKind::Dict(pairs) => {
                let mut out = BTreeMap::new();
                for (k, v) in pairs { let key = self.eval(k, scope)?.show(); out.insert(key, self.eval(v, scope)?); }
                Value::Dict(Rc::new(RefCell::new(out)))
            }
            ExprKind::Unary(op, inner) => {
                let v = self.eval(inner, scope)?;
                match (*op, v) {
                    ("not", v) => Value::Bool(!v.truthy()),
                    (_, Value::Int(n)) => match n.checked_neg() { Some(n) => Value::Int(n), None => return fail(line, "The number became too large") },
                    (_, Value::Float(n)) => Value::Float(-n),
                    (_, v) => return fail(line, format!("Can't make a {} negative", v.kind())),
                }
            }
            ExprKind::Binary(op, a, b) => {
                let a = self.eval(a, scope)?;
                match *op {
                    "and" if !a.truthy() => Value::Bool(false),
                    "or" if a.truthy() => Value::Bool(true),
                    "and" | "or" => Value::Bool(self.eval(b, scope)?.truthy()),
                    op => { let b = self.eval(b, scope)?; binary(op, a, b, line)? }
                }
            }
            ExprKind::Call(callee, args) => {
                let callee = self.eval(callee, scope)?; let mut values = Vec::with_capacity(args.len());
                for a in args { values.push(self.eval(a, scope)?); }
                self.call(callee, values, line)?
            }
            ExprKind::Index(owner, index) => {
                let owner = self.eval(owner, scope)?; let index = self.eval(index, scope)?;
                match &owner {
                    Value::List(l) => { let l = l.borrow(); l[position(&index, l.len(), line)?].clone() }
                    Value::Str(s) => { let chars: Vec<char> = s.chars().collect(); Value::str(chars[position(&index, chars.len(), line)?].to_string()) }
                    Value::Dict(d) => match d.borrow().get(&index.show()) {
                        Some(v) => v.clone(), None => return fail(line, format!("There is no key '{}'", index.show())),
                    },
                    _ => return fail(line, format!("Can't take an item from a {}", owner.kind())),
                }
            }
            ExprKind::Member(owner, name) => {
                let owner = self.eval(owner, scope)?;
                match &owner {
                    Value::Module(module, inner) => match inner.borrow().vars.get(name) {
                        Some((v, _)) => v.clone(), None => return fail(line, format!("The module '{module}' has no '{name}'")),
                    },
                    Value::List(_) | Value::Dict(_) => Value::Method(Box::new(owner.clone()), name.clone()),
                    _ => return fail(line, format!("A {} has no '{name}'", owner.kind())),
                }
            }
        })
    }
    fn call(&mut self, callee: Value, args: Vec<Value>, line: usize) -> Result<Value, Error> {
        match callee {
            Value::Builtin(name) => builtins::call(name, &args, line),
            Value::Method(owner, name) => builtins::method(&owner, &name, &args, line),
            Value::Function(f, captured, file) => {
                if args.len() != f.params.len() { return fail(line, format!("'{}' needs {} value(s) but got {}", f.name, f.params.len(), args.len())); }
                if self.calls >= MAX_CALLS {
                    return Err(Error::new(line, format!("'{}' called itself too many times", f.name)).hint("Check that the function has a way to stop"));
                }
                let local = Env::new(Some(captured));
                for (p, a) in f.params.iter().zip(args) { local.borrow_mut().vars.insert(p.clone(), (a, false)); }
                self.calls += 1; let old_file = std::mem::replace(&mut self.file, file);
                let result = self.block(&f.body, &local).map_err(|e| e.in_file(&self.file));
                self.file = old_file; self.calls -= 1;
                match result? { Flow::Return(v) => Ok(v), _ => Ok(Value::None) }
            }
            other => fail(line, format!("A {} can't be called like a function", other.kind())),
        }
    }
}
