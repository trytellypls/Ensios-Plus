//! Turns source text into tokens, including INDENT / DEDENT for blocks.
use crate::error::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Int(i64), Float(f64), Str(String), Name(String), Kw(&'static str), Sym(&'static str),
    Newline, Indent, Dedent, Eof,
}
#[derive(Debug, Clone)]
pub struct Token { pub tok: Tok, pub line: usize }

const KEYWORDS: &[&str] = &[
    "say", "let", "const", "if", "else", "repeat", "while", "for", "in", "function", "return",
    "break", "continue", "import", "as", "and", "or", "not", "true", "false", "none",
];
const SYMBOLS: &[&str] = &[
    "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "//", "+", "-", "*", "/", "%", "<", ">", "=",
    "(", ")", "[", "]", "{", "}", ",", ":", ".",
];

pub fn lex(source: &str) -> Result<Vec<Token>, Error> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut out = Vec::new();
    let mut indents = vec![0usize];
    let mut depth = 0usize;
    let mut last_line = 1;
    for (index, text) in source.lines().enumerate() {
        let line = index + 1;
        last_line = line;
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        if depth == 0 {
            while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') { i += 1; }
            if i == chars.len() || chars[i] == '#' { continue; }
            if chars[..i].contains(&'\t') {
                return Err(Error::new(line, "Tabs can't be used for indentation").hint("Use 4 spaces instead"));
            }
            if i > *indents.last().unwrap() {
                indents.push(i); out.push(Token { tok: Tok::Indent, line });
            } else {
                while i < *indents.last().unwrap() { indents.pop(); out.push(Token { tok: Tok::Dedent, line }); }
                if i != *indents.last().unwrap() {
                    return Err(Error::new(line, "This line's indentation doesn't match any block")
                        .hint("Line it up with the lines above, using 4 spaces per level"));
                }
            }
        }
        while i < chars.len() {
            let c = chars[i];
            if c == ' ' || c == '\t' { i += 1; }
            else if c == '#' { break; }
            else if c.is_ascii_digit() {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') { i += 1; }
                let mut is_float = false;
                if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                    is_float = true; i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                }
                let s: String = chars[start..i].iter().filter(|c| **c != '_').collect();
                let tok = if is_float {
                    Tok::Float(s.parse().map_err(|_| Error::new(line, "Invalid number"))?)
                } else { Tok::Int(s.parse().map_err(|_| Error::new(line, "This number is too large"))?) };
                out.push(Token { tok, line });
            } else if c.is_alphabetic() || c == '_' {
                let start = i;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') { i += 1; }
                let word: String = chars[start..i].iter().collect();
                let tok = match KEYWORDS.iter().find(|k| **k == word) {
                    Some(k) => Tok::Kw(k), None => Tok::Name(word),
                };
                out.push(Token { tok, line });
            } else if c == '"' || c == '\'' {
                i += 1; let mut s = String::new();
                loop {
                    let Some(&ch) = chars.get(i) else {
                        return Err(Error::new(line, "This text is missing its closing quote"));
                    };
                    i += 1;
                    if ch == c { break; }
                    if ch != '\\' { s.push(ch); continue; }
                    let esc = chars.get(i).copied(); i += 1;
                    match esc {
                        Some('n') => s.push('\n'), Some('t') => s.push('\t'), Some('\\') => s.push('\\'),
                        Some('"') => s.push('"'), Some('\'') => s.push('\''),
                        _ => return Err(Error::new(line, "Unknown escape in text").hint("Write \\\\ for a single backslash")),
                    }
                }
                out.push(Token { tok: Tok::Str(s), line });
            } else {
                let rest: String = chars[i..chars.len().min(i + 2)].iter().collect();
                let Some(sym) = SYMBOLS.iter().find(|s| rest.starts_with(**s)) else {
                    return Err(Error::new(line, format!("Unexpected character '{c}'")));
                };
                match *sym { "(" | "[" | "{" => depth += 1, ")" | "]" | "}" => depth = depth.saturating_sub(1), _ => {} }
                i += sym.len(); out.push(Token { tok: Tok::Sym(sym), line });
            }
        }
        if depth == 0 { out.push(Token { tok: Tok::Newline, line }); }
    }
    if depth > 0 { return Err(Error::new(last_line, "A bracket was opened but never closed")); }
    while indents.len() > 1 { indents.pop(); out.push(Token { tok: Tok::Dedent, line: last_line }); }
    out.push(Token { tok: Tok::Eof, line: last_line });
    Ok(out)
}