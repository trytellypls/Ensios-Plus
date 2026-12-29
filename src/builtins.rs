//! Built-in functions and list / dictionary methods.
use crate::error::Error;
use crate::value::Value;
use std::io::{BufRead, Write};

pub const NAMES: &[&str] = &["len", "str", "int", "float", "type", "ask", "range"];

const MAX_ITEMS: i64 = 10_000_000;

fn arity(name: &str, args: &[Value], n: usize, line: usize) -> Result<(), Error> {
    if args.len() == n {
        Ok(())
    } else {
        Err(Error::new(line, format!("'{name}' needs {n} value(s) but got {}", args.len())))
    }
}

pub fn call(name: &str, args: &[Value], line: usize) -> Result<Value, Error> {
    let fail = |m: String| Error::new(line, m);
    if name == "range" {
        let (start, end) = match args {
            [Value::Int(end)] => (0, *end),
            [Value::Int(start), Value::Int(end)] => (*start, *end),
            _ => return Err(fail("'range' needs one or two integers".into())),
        };
        if end.saturating_sub(start) > MAX_ITEMS {
            return Err(fail("That range is too large".into()));
        }
        return Ok(Value::list((start..end).map(Value::Int).collect()));
    }
    if name == "ask" {
        if args.len() > 1 {
            return Err(fail("'ask' takes at most one value".into()));
        }
        if let Some(prompt) = args.first() {
            print!("{}", prompt.show());
            let _ = std::io::stdout().flush();
        }
        let mut input = String::new();
        std::io::stdin().lock().read_line(&mut input)
            .map_err(|e| fail(format!("Couldn't read input: {e}")))?;
        return Ok(Value::str(input.trim_end_matches(['\\r', '\\n'])));
    }
    arity(name, args, 1, line)?;
    let v = &args[0];
    let cant = || fail(format!("Can't use '{name}' on {} '{}'", v.kind(), v.show()));
    Ok(match name {
        "len" => Value::Int(match v {
            Value::Str(s) => s.chars().count() as i64,
            Value::List(l) => l.borrow().len() as i64,
            Value::Dict(d) => d.borrow().len() as i64,
            _ => return Err(cant()),
        }),
        "str" => Value::str(v.show()),
        "type" => Value::str(v.kind()),
        "int" => Value::Int(match v {
            Value::Int(n) => *n,
            Value::Float(n) if n.is_finite() && n.abs() < 9.2e18 => *n as i64,
            Value::Str(s) => s.trim().parse().map_err(|_| cant())?,
            _ => return Err(cant()),
        }),
        "float" => Value::Float(match v {
            Value::Int(n) => *n as f64,
            Value::Float(n) => *n,
            Value::Str(s) => s.trim().parse().map_err(|_| cant())?,
            _ => return Err(cant()),
        }),
        _ => return Err(fail(format!("Unknown built-in '{name}'"))),
    })
}

pub fn method(owner: &Value, name: &str, args: &[Value], line: usize) -> Result<Value, Error> {
    match (owner, name) {
        (Value::List(l), "add") => {
            arity(name, args, 1, line)?;
            if l.borrow().len() as i64 >= MAX_ITEMS {
                return Err(Error::new(line, "This list is too large"));
            }
            l.borrow_mut().push(args[0].clone());
            Ok(Value::None)
        }
        (Value::List(l), "pop") => {
            arity(name, args, 0, line)?;
            l.borrow_mut().pop().ok_or_else(|| Error::new(line, "Can't pop from an empty list"))
        }
        (Value::Dict(d), "keys") => {
            arity(name, args, 0, line)?;
            Ok(Value::list(d.borrow().keys().map(Value::str).collect()))
        }
        (Value::Dict(d), "remove") => {
            arity(name, args, 1, line)?;
            Ok(d.borrow_mut().remove(&args[0].show()).unwrap_or(Value::None))
        }
        _ => Err(Error::new(line, format!("A {} has no '{name}'", owner.kind()))),
    }
}
