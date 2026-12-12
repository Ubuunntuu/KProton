//! Minimal Valve KeyValues (text VDF) parser. Handles quoted/unquoted tokens,
//! escape sequences, `//` comments and nesting. Conditionals (`[$WIN32]`) are
//! skipped. Depth is bounded to resist malicious input.
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value { Str(String), Obj(Obj) }

/// Keys are case-insensitive in Valve's format; we keep insertion order of
/// duplicates by storing a Vec and looking up case-insensitively.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Obj(pub Vec<(String, Value)>);

impl Obj {
    pub fn get(&self, k: &str) -> Option<&Value> { self.0.iter().find(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, v)| v) }
    pub fn str(&self, k: &str) -> Option<&str> { match self.get(k)? { Value::Str(s) => Some(s), _ => None } }
    pub fn obj(&self, k: &str) -> Option<&Obj> { match self.get(k)? { Value::Obj(o) => Some(o), _ => None } }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> { self.0.iter().map(|(k, v)| (k.as_str(), v)) }
    pub fn to_map(&self) -> BTreeMap<String, String> {
        self.0.iter().filter_map(|(k, v)| match v { Value::Str(s) => Some((k.clone(), s.clone())), _ => None }).collect()
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum VdfError {
    #[error("unexpected end of input")] Eof,
    #[error("unexpected '{0}' at byte {1}")] Unexpected(char, usize),
    #[error("nesting too deep")] TooDeep,
}

const MAX_DEPTH: usize = 64;

#[derive(Debug, PartialEq)]
enum Tok { S(String), Open, Close }

struct Lexer<'a> { s: &'a [u8], i: usize }

impl Lexer<'_> {
    fn skip(&mut self) {
        loop {
            while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() { self.i += 1; }
            if self.s[self.i..].starts_with(b"//") {
                while self.i < self.s.len() && self.s[self.i] != b'\n' { self.i += 1; }
            } else if self.i < self.s.len() && self.s[self.i] == b'[' {
                while self.i < self.s.len() && self.s[self.i] != b']' { self.i += 1; }
                self.i += 1;
            } else { break; }
        }
    }
    fn next(&mut self) -> Result<Option<Tok>, VdfError> {
        self.skip();
        let Some(&c) = self.s.get(self.i) else { return Ok(None) };
        match c {
            b'{' => { self.i += 1; Ok(Some(Tok::Open)) }
            b'}' => { self.i += 1; Ok(Some(Tok::Close)) }
            b'"' => {
                self.i += 1;
                let mut out = Vec::new();
                loop {
                    let &b = self.s.get(self.i).ok_or(VdfError::Eof)?;
                    self.i += 1;
                    match b {
                        b'"' => break,
                        b'\\' => {
                            let &e = self.s.get(self.i).ok_or(VdfError::Eof)?; self.i += 1;
                            out.push(match e { b'n' => b'\n', b't' => b'\t', other => other });
                        }
                        _ => out.push(b),
                    }
                }
                Ok(Some(Tok::S(String::from_utf8_lossy(&out).into_owned())))
            }
            _ => {
                let st = self.i;
                while self.i < self.s.len() && !self.s[self.i].is_ascii_whitespace() && !b"{}\"".contains(&self.s[self.i]) { self.i += 1; }
                Ok(Some(Tok::S(String::from_utf8_lossy(&self.s[st..self.i]).into_owned())))
            }
        }
    }
}

fn parse_obj(lx: &mut Lexer, depth: usize, top: bool) -> Result<Obj, VdfError> {
    if depth > MAX_DEPTH { return Err(VdfError::TooDeep); }
    let mut o = Obj::default();
    loop {
        let key = match lx.next()? {
            None if top => return Ok(o),
            None => return Err(VdfError::Eof),
            Some(Tok::Close) if !top => return Ok(o),
            Some(Tok::S(k)) => k,
            Some(_) => return Err(VdfError::Unexpected(lx.s[lx.i - 1] as char, lx.i - 1)),
        };
        match lx.next()?.ok_or(VdfError::Eof)? {
            Tok::S(v) => o.0.push((key, Value::Str(v))),
            Tok::Open => o.0.push((key, Value::Obj(parse_obj(lx, depth + 1, false)?))),
            Tok::Close => return Err(VdfError::Unexpected('}', lx.i - 1)),
        }
    }
}

pub fn parse(s: &str) -> Result<Obj, VdfError> { parse_obj(&mut Lexer { s: s.as_bytes(), i: 0 }, 0, true) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_and_comments() {
        let o = parse("\"compatibilitytools\"\n{\n \"compat_tools\" { \"GE\" // c\n { \"install_path\" \".\" \"display_name\" \"GE \\\"x\\\"\" } } }").unwrap();
        let t = o.obj("compatibilitytools").unwrap().obj("compat_tools").unwrap().obj("ge").unwrap();
        assert_eq!(t.str("install_path"), Some("."));
        assert_eq!(t.str("display_name"), Some("GE \"x\""));
    }
    #[test]
    fn unquoted_and_conditionals() {
        let o = parse("root { key value [$WIN32] other \"x\" }").unwrap();
        assert_eq!(o.obj("root").unwrap().str("key"), Some("value"));
        assert_eq!(o.obj("root").unwrap().str("other"), Some("x"));
    }
    #[test]
    fn errors() {
        assert_eq!(parse("\"a\" { \"b\" \"c\""), Err(VdfError::Eof));
        assert!(parse("\"unterminated").is_err());
        assert_eq!(parse(&"a {".repeat(100)), Err(VdfError::TooDeep));
    }
}
