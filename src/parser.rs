//! Recursive descent parser: tokens to syntax tree.
use crate::ast::*;
use crate::error::Error;
use crate::lexer::{lex, Tok, Token};
use std::rc::Rc;

const MAX_DEPTH: usize = 200;
pub fn parse(source: &str) -> Result<Vec<Stmt>, Error> {
    let mut p = Parser { tokens: lex(source)?, pos: 0, depth: 0, loops: 0, functions: 0 };
    let mut out = Vec::new();
    while p.peek() != &Tok::Eof { out.push(p.statement()?); }
    Ok(out)
}
struct Parser { tokens: Vec<Token>, pos: usize, depth: usize, loops: usize, functions: usize }
fn describe(t: &Tok) -> String {
    match t {
        Tok::Int(n) => format!("the number {n}"), Tok::Float(n) => format!("the number {n}"),
        Tok::Str(_) => "some text".into(), Tok::Name(n) => format!("'{n}'"), Tok::Kw(k) => format!("'{k}'"),
        Tok::Sym(s) => format!("'{s}'"), Tok::Newline => "the end of the line".into(),
        Tok::Indent => "an indented line".into(), Tok::Dedent => "the end of the block".into(),
        Tok::Eof => "the end of the file".into(),
    }
}
impl Parser {
    fn peek(&self) -> &Tok { &self.tokens[self.pos].tok }
    fn line(&self) -> usize { self.tokens[self.pos].line }
    fn next(&mut self) -> Tok {
        let t = self.tokens[self.pos].tok.clone();
        if self.pos + 1 < self.tokens.len() { self.pos += 1; }
        t
    }
    fn err(&self, message: impl Into<String>) -> Error { Error::new(self.line(), message) }
    fn sym(&mut self, s: &'static str) -> bool { let found = self.peek() == &Tok::Sym(s); if found { self.next(); } found }
    fn kw(&mut self, k: &'static str) -> bool { let found = self.peek() == &Tok::Kw(k); if found { self.next(); } found }
    fn expect(&mut self, s: &'static str) -> Result<(), Error> {
        if self.sym(s) { Ok(()) } else { Err(self.err(format!("Expected '{s}' but found {}", describe(self.peek())))) }
    }
    fn name(&mut self) -> Result<String, Error> {
        match self.peek().clone() {
            Tok::Name(n) => { self.next(); Ok(n) }
            Tok::Kw(k) => Err(self.err(format!("'{k}' is a reserved word and can't be a name"))),
            other => Err(self.err(format!("Expected a name but found {}", describe(&other)))),
        }
    }
    fn end_line(&mut self) -> Result<(), Error> {
        if self.peek() == &Tok::Newline { self.next(); Ok(()) }
        else { Err(self.err(format!("Unexpected {} after this statement", describe(self.peek())))) }
    }
    fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH { return Err(self.err("This code is nested too deeply")); }
        Ok(())
    }
    fn block(&mut self) -> Result<Vec<Stmt>, Error> {
        self.expect(":")?; self.end_line()?;
        if self.peek() != &Tok::Indent {
            return Err(self.err("Expected an indented block after ':'").hint("Indent the next line by 4 spaces"));
        }
        self.next(); self.enter()?; let mut out = Vec::new();
        while !matches!(self.peek(), Tok::Dedent | Tok::Eof) { out.push(self.statement()?); }
        self.next(); self.depth -= 1; Ok(out)
    }
    fn loop_body(&mut self) -> Result<Vec<Stmt>, Error> { self.loops += 1; let body = self.block(); self.loops -= 1; body }
    fn statement(&mut self) -> Result<Stmt, Error> {
        let line = self.line(); let done = |kind| Ok(Stmt { line, kind });
        if self.kw("if") {
            let mut arms = Vec::new(); let mut otherwise = Vec::new(); let cond = self.expr()?;
            arms.push((cond, self.block()?));
            while self.kw("else") {
                if self.kw("if") { let cond = self.expr()?; arms.push((cond, self.block()?)); }
                else { otherwise = self.block()?; break; }
            }
            return done(StmtKind::If { arms, otherwise });
        }
        if self.kw("repeat") { let count = self.expr()?; return done(StmtKind::Repeat(count, self.loop_body()?)); }
        if self.kw("while") { let cond = self.expr()?; return done(StmtKind::While(cond, self.loop_body()?)); }
        if self.kw("for") {
            let name = self.name()?;
            if !self.kw("in") { return Err(self.err("Expected 'in' after the loop variable")); }
            let items = self.expr()?; return done(StmtKind::For(name, items, self.loop_body()?));
        }
        if self.kw("function") {
            let name = self.name()?; self.expect("(")?; let mut params = Vec::new();
            while !self.sym(")") {
                let p = self.name()?;
                if params.contains(&p) { return Err(self.err(format!("The parameter '{p}' is listed twice"))); }
                params.push(p);
                if !self.sym(",") { self.expect(")")?; break; }
            }
            let loops = std::mem::replace(&mut self.loops, 0);
            self.functions += 1; let body = self.block(); self.functions -= 1; self.loops = loops;
            return done(StmtKind::Function(Rc::new(Function { name, params, body: body? })));
        }
        let kind = if self.kw("say") { StmtKind::Say(self.expr()?) }
        else if self.peek() == &Tok::Kw("let") || self.peek() == &Tok::Kw("const") {
            let constant = self.next() == Tok::Kw("const"); let name = self.name()?; self.expect("=")?;
            StmtKind::Let { name, value: self.expr()?, constant }
        } else if self.kw("return") {
            if self.functions == 0 { return Err(self.err("'return' can only be used inside a function")); }
            let value = if self.peek() == &Tok::Newline { None } else { Some(self.expr()?) };
            StmtKind::Return(value)
        } else if self.peek() == &Tok::Kw("break") || self.peek() == &Tok::Kw("continue") {
            if self.loops == 0 { return Err(self.err("'break' and 'continue' can only be used inside a loop")); }
            if self.next() == Tok::Kw("break") { StmtKind::Break } else { StmtKind::Continue }
        } else if self.kw("import") {
            let mut path = vec![self.name()?]; while self.sym(".") { path.push(self.name()?); }
            let alias = if self.kw("as") { self.name()? } else { path.last().cloned().unwrap_or_default() };
            StmtKind::Import { path, alias }
        } else if self.peek() == &Tok::Indent {
            return Err(self.err("This line is indented but no block was started").hint("Remove the extra spaces, or end the line above with ':'"));
        } else {
            let target = self.expr()?;
            let op = ["=", "+=", "-=", "*=", "/="].into_iter().find(|op| self.sym(op));
            match op {
                Some(op) => {
                    if !matches!(target.kind, ExprKind::Name(_) | ExprKind::Index(..)) { return Err(self.err("You can't assign a value to this")); }
                    StmtKind::Assign { target, op, value: self.expr()? }
                }
                None => StmtKind::Expr(target),
            }
        };
        self.end_line()?; done(kind)
    }
    fn expr(&mut self) -> Result<Expr, Error> { self.enter()?; let e = self.binary(0); self.depth -= 1; e }
    fn binary(&mut self, level: usize) -> Result<Expr, Error> {
        const LEVELS: &[&[&str]] = &[&["or"], &["and"], &["==", "!=", "<", ">", "<=", ">=", "in"], &["+", "-"], &["*", "/", "//", "%"]];
        if level == LEVELS.len() { return self.unary(); }
        if level == 2 && self.peek() == &Tok::Kw("not") {
            let line = self.line(); self.next(); self.enter()?; let inner = self.binary(2)?; self.depth -= 1;
            return Ok(Expr { line, kind: ExprKind::Unary("not", Box::new(inner)) });
        }
        let mut left = self.binary(level + 1)?; let mut chain = 0;
        loop {
            let found = match self.peek() { Tok::Sym(s) | Tok::Kw(s) if LEVELS[level].contains(s) => *s, _ => return Ok(left) };
            let line = self.line(); self.next(); chain += 1;
            if level == 2 && chain > 1 { return Err(self.err("Comparisons can't be chained").hint("Use 'and', for example: 1 < x and x < 10")); }
            if chain > 1000 { return Err(self.err("This expression is too long")); }
            let right = self.binary(level + 1)?;
            left = Expr { line, kind: ExprKind::Binary(found, Box::new(left), Box::new(right)) };
        }
    }
    fn unary(&mut self) -> Result<Expr, Error> {
        let line = self.line();
        if self.sym("-") { self.enter()?; let inner = self.unary()?; self.depth -= 1; return Ok(Expr { line, kind: ExprKind::Unary("-", Box::new(inner)) }); }
        self.postfix()
    }
    fn list_until(&mut self, close: &'static str) -> Result<Vec<Expr>, Error> {
        let mut out = Vec::new();
        while !self.sym(close) { out.push(self.expr()?); if !self.sym(",") { self.expect(close)?; break; } }
        Ok(out)
    }
    fn postfix(&mut self) -> Result<Expr, Error> {
        let mut e = self.primary()?; let mut chain = 0;
        loop {
            let line = self.line();
            let kind = if self.sym("(") { ExprKind::Call(Box::new(e), self.list_until(")")?) }
            else if self.sym("[") { let index = self.expr()?; self.expect("]")?; ExprKind::Index(Box::new(e), Box::new(index)) }
            else if self.sym(".") { ExprKind::Member(Box::new(e), self.name()?) }
            else { return Ok(e); };
            chain += 1; if chain > 1000 { return Err(self.err("This expression is too long")); }
            e = Expr { line, kind };
        }
    }
    fn primary(&mut self) -> Result<Expr, Error> {
        let line = self.line();
        let kind = match self.next() {
            Tok::Int(n) => ExprKind::Int(n), Tok::Float(n) => ExprKind::Float(n), Tok::Str(s) => ExprKind::Str(s),
            Tok::Name(n) => ExprKind::Name(n), Tok::Kw("true") => ExprKind::Bool(true),
            Tok::Kw("false") => ExprKind::Bool(false), Tok::Kw("none") => ExprKind::None,
            Tok::Sym("(") => { let e = self.expr()?; self.expect(")")?; return Ok(e); }
            Tok::Sym("[") => ExprKind::List(self.list_until("]")?),
            Tok::Sym("{") => {
                let mut pairs = Vec::new();
                while !self.sym("}") { let key = self.expr()?; self.expect(":")?; pairs.push((key, self.expr()?)); if !self.sym(",") { self.expect("}")?; break; } }
                ExprKind::Dict(pairs)
            }
            other => return Err(Error::new(line, format!("Expected a value but found {}", describe(&other)))),
        };
        Ok(Expr { line, kind })
    }
}