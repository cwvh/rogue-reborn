//! Splits console lines into tokens, and quotes tokens back.
//!
//! Whitespace separates tokens. Double quotes group words into one token. Inside quotes, `\\`
//! and `\"` are the only escapes. Outside quotes, a backslash is a plain character. `//` starts
//! a comment, unless it is inside a token.

pub fn tokenize(line: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_token = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some('\\') => cur.push('\\'),
                            Some('"') => cur.push('"'),
                            Some(other) => return Err(format!("bad escape \\{other} in quotes")),
                            None => return Err("missing closing quote".to_string()),
                        },
                        Some(other) => cur.push(other),
                        None => return Err("missing closing quote".to_string()),
                    }
                }
            }
            '/' if !in_token && chars.peek() == Some(&'/') => break,
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            c => {
                in_token = true;
                cur.push(c);
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    Ok(tokens)
}

/// Writes a token so that tokenize reads it back unchanged
pub fn quote(s: &str) -> String {
    let plain = !s.is_empty() && !s.contains("//") && !s.contains(|c: char| c.is_whitespace() || c == '"' || c == '\\');
    if plain {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(line: &str) -> Vec<String> {
        tokenize(line).unwrap()
    }

    #[test]
    fn splits_on_whitespace() {
        assert_eq!(toks("  bind  W\t+forward "), ["bind", "W", "+forward"]);
        assert!(toks("").is_empty());
        assert!(toks("   ").is_empty());
    }

    #[test]
    fn quotes_group() {
        assert_eq!(toks(r#"bind K "toggle r_sky""#), ["bind", "K", "toggle r_sky"]);
        assert_eq!(toks(r#"a "" b"#), ["a", "", "b"]);
        assert_eq!(toks(r#"x"y z"w"#), ["xy zw"]);
    }

    #[test]
    fn escapes_in_quotes() {
        assert_eq!(toks(r#""a\"b\\c""#), [r#"a"b\c"#]);
        assert!(tokenize(r#""a\nb""#).is_err());
        assert_eq!(toks(r"c:\dir"), [r"c:\dir"]);
    }

    #[test]
    fn comments_start_at_a_boundary() {
        assert!(toks("// nothing").is_empty());
        assert_eq!(toks("bind K use // note"), ["bind", "K", "use"]);
        assert_eq!(toks("a//b"), ["a//b"]);
        assert_eq!(toks(r#""//" x"#), ["//", "x"]);
        assert_eq!(toks(r#""a"//b"#), ["a//b"]);
    }

    #[test]
    fn bad_quoting_is_rejected() {
        assert!(tokenize(r#"bind K "oops"#).is_err());
        assert!(tokenize(r#""trailing\"#).is_err());
        assert!(tokenize(r#"a "b\"#).is_err());
    }

    #[test]
    fn quote_round_trips() {
        for s in ["", " ", "a b", "plain", "say \"hi\"", r"back\slash", r"\", "\"", "//", "a//b", "// x", "tab\there", "new\nline", "\\\"", "ünï code", "+forward"] {
            assert_eq!(tokenize(&quote(s)).unwrap(), [s], "for {s:?}");
        }
    }

    #[test]
    fn quote_leaves_plain_words_bare() {
        assert_eq!(quote("+forward"), "+forward");
        assert_eq!(quote("r_sky"), "r_sky");
        assert_eq!(quote(""), "\"\"");
        assert_eq!(quote("a b"), "\"a b\"");
    }
}
