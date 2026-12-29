//! Runtime values and variable scopes.
use crate::ast::Function;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

pub type Scope = Rc<RefCell<Env>>;

#[derive(Default)]
pub struct Env {
    pub vars: HashMap<String, (Value, bool)>,
    pub parent: Option<Scope>,
}

impl Env {
    pub fn new(parent: Option<Scope>) -> Scope {
        Rc::new(RefCell::new(Env { vars: HashMap::new(), parent }))
    }
}

#[derive(Clone)]
pub enum Value {
    None, Bool(bool), Int(i64), Float(f64), Str(Rc<str>),
    List(Rc<RefCell<Vec<Value>>>), Dict(Rc<RefCell<BTreeMap<String, Value>>>),
    Function(Rc<Function>, Scope, Rc<str>), Builtin(&'static str),
    Method(Box<Value>, String), Module(Rc<str>, Scope),
}

impl Value {
    pub fn str(s: impl AsRef<str>) -> Value { Value::Str(Rc::from(s.as_ref())) }
    pub fn list(items: Vec<Value>) -> Value { Value::List(Rc::new(RefCell::new(items))) }
    pub fn kind(&self) -> &'static str {
        match self {
            Value::None => "none", Value::Bool(_) => "boolean", Value::Int(_) => "integer",
            Value::Float(_) => "float", Value::Str(_) => "string", Value::List(_) => "list",
            Value::Dict(_) => "dictionary", Value::Function(..) | Value::Builtin(_) | Value::Method(..) => "function",
            Value::Module(..) => "module",
        }
    }
    pub fn truthy(&self) -> bool {
        match self {
            Value::None => false, Value::Bool(b) => *b, Value::Int(n) => *n != 0,
            Value::Float(n) => *n != 0.0, Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.borrow().is_empty(), Value::Dict(d) => !d.borrow().is_empty(), _ => true,
        }
    }
    pub fn equals(&self, other: &Value) -> bool { self.equals_at(other, 0) }
    fn equals_at(&self, other: &Value, depth: usize) -> bool {
        use Value::*;
        match (self, other) {
            (None, None) => true, (Bool(a), Bool(b)) => a == b, (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a == b, (Int(a), Float(b)) | (Float(b), Int(a)) => *a as f64 == *b,
            (Str(a), Str(b)) => a == b,
            (List(a), List(b)) => {
                if Rc::ptr_eq(a, b) { return true; }
                let (a, b) = (a.borrow(), b.borrow());
                depth < 64 && a.len() == b.len() && a.iter().zip(b.iter()).all(|(x,y)| x.equals_at(y, depth+1))
            }
            (Dict(a), Dict(b)) => {
                if Rc::ptr_eq(a, b) { return true; }
                let (a, b) = (a.borrow(), b.borrow());
                depth < 64 && a.len() == b.len() && a.iter().zip(b.iter()).all(|((k,x),(j,y))| k == j && x.equals_at(y, depth+1))
            }
            _ => false,
        }
    }
    pub fn show(&self) -> String {
        let mut out = String::new(); self.write(&mut out, false, 0); out
    }
    fn write(&self, out: &mut String, quoted: bool, depth: usize) {
        match self {
            Value::None => out.push_str("none"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Int(n) => out.push_str(&n.to_string()),
            Value::Float(n) => out.push_str(&format!("{n:?}")),
            Value::Str(s) if quoted => out.push_str(&format!("\"{s}\"")),
            Value::Str(s) => out.push_str(s),
            Value::List(_) | Value::Dict(_) if depth > 16 => out.push_str("..."),
            Value::List(l) => { out.push('['); for (i,v) in l.borrow().iter().enumerate() { if i>0 { out.push_str(", "); } v.write(out,true,depth+1); } out.push(']'); }
            Value::Dict(d) => { out.push('{'); for (i,(k,v)) in d.borrow().iter().enumerate() { if i>0 { out.push_str(", "); } out.push_str(&format!("\"{k}\": ")); v.write(out,true,depth+1); } out.push('}'); }
            Value::Function(f,..) => out.push_str(&format!("<function {}>", f.name)),
            Value::Builtin(n) => out.push_str(&format!("<function {n}>")),
            Value::Method(_,n) => out.push_str(&format!("<function {n}>")),
            Value::Module(n,_) => out.push_str(&format!("<module {n}>")),
        }
    }
}
