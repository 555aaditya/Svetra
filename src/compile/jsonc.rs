//! A small editor for `supabase/config.jsonc`, the config file Supabase CLI 3.4 writes. Like the
//! TOML one in `config.rs` it changes only the keys Svetra owns and keeps every other byte,
//! comments included. It understands just enough JSONC to find an object's members: strings,
//! `//` and `/* */` comments, nested objects, and arrays and scalars as opaque values.

#[derive(Debug)]
struct Member {
    key: String,
    value: Value,
}

#[derive(Debug)]
enum Kind {
    /// The members of an object, in order.
    Object(Vec<Member>),
    /// A string, number, boolean, null or array, kept as source text.
    Scalar,
}

/// A value and where it sits in the source: `src[start..end]`. An object spans its braces.
#[derive(Debug)]
struct Value {
    start: usize,
    end: usize,
    kind: Kind,
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn skip(&mut self) {
        let n = self.s.len();
        while self.i < n {
            match self.s[self.i] {
                b' ' | b'\t' | b'\r' | b'\n' => self.i += 1,
                b'/' if self.s.get(self.i + 1) == Some(&b'/') => {
                    while self.i < n && self.s[self.i] != b'\n' {
                        self.i += 1;
                    }
                }
                b'/' if self.s.get(self.i + 1) == Some(&b'*') => {
                    self.i += 2;
                    while self.i + 1 < n && !(self.s[self.i] == b'*' && self.s[self.i + 1] == b'/')
                    {
                        self.i += 1;
                    }
                    self.i = (self.i + 2).min(n);
                }
                _ => break,
            }
        }
    }

    /// A string starting at `self.i` (a quote): its raw text between the quotes, and the
    /// position after the closing quote.
    fn string(&mut self) -> Option<String> {
        if self.s.get(self.i) != Some(&b'"') {
            return None;
        }
        let start = self.i + 1;
        self.i += 1;
        while self.i < self.s.len() {
            match self.s[self.i] {
                b'\\' => self.i += 2,
                b'"' => {
                    let text = String::from_utf8_lossy(&self.s[start..self.i]).into_owned();
                    self.i += 1;
                    return Some(text);
                }
                _ => self.i += 1,
            }
        }
        None
    }

    /// An array, skipped as one opaque value (strings and comments inside are not scanned for
    /// brackets).
    fn array(&mut self) -> Option<()> {
        let mut depth = 0usize;
        while self.i < self.s.len() {
            match self.s[self.i] {
                b'"' => {
                    self.string()?;
                    continue;
                }
                b'/' if matches!(self.s.get(self.i + 1), Some(b'/') | Some(b'*')) => {
                    self.skip();
                    continue;
                }
                b'[' => depth += 1,
                b']' => {
                    depth -= 1;
                    if depth == 0 {
                        self.i += 1;
                        return Some(());
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
        None
    }

    fn value(&mut self) -> Option<Value> {
        self.skip();
        let start = self.i;
        match *self.s.get(self.i)? {
            b'{' => self.object(),
            b'"' => {
                self.string()?;
                Some(Value {
                    start,
                    end: self.i,
                    kind: Kind::Scalar,
                })
            }
            b'[' => {
                self.array()?;
                Some(Value {
                    start,
                    end: self.i,
                    kind: Kind::Scalar,
                })
            }
            _ => {
                while self.i < self.s.len()
                    && !matches!(
                        self.s[self.i],
                        b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n' | b'/'
                    )
                {
                    self.i += 1;
                }
                (self.i > start).then_some(Value {
                    start,
                    end: self.i,
                    kind: Kind::Scalar,
                })
            }
        }
    }

    fn object(&mut self) -> Option<Value> {
        let start = self.i;
        self.i += 1;
        let mut members = Vec::new();
        loop {
            self.skip();
            match *self.s.get(self.i)? {
                b'}' => {
                    self.i += 1;
                    return Some(Value {
                        start,
                        end: self.i,
                        kind: Kind::Object(members),
                    });
                }
                b',' => self.i += 1,
                _ => {
                    let key = self.string()?;
                    self.skip();
                    if self.s.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    let value = self.value()?;
                    members.push(Member { key, value });
                }
            }
        }
    }
}

/// The root object, or `None` when `src` isn't an object this reader understands.
fn parse(src: &str) -> Option<Value> {
    let mut p = Parser {
        s: src.as_bytes(),
        i: 0,
    };
    let root = p.value()?;
    p.skip();
    (p.i == src.len() && matches!(root.kind, Kind::Object(_))).then_some(root)
}

/// The object at `path` below `root`.
fn descend<'a>(root: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut at = root;
    for seg in path {
        let Kind::Object(ms) = &at.kind else {
            return None;
        };
        at = &ms.iter().find(|m| m.key == *seg)?.value;
    }
    matches!(at.kind, Kind::Object(_)).then_some(at)
}

fn members(v: &Value) -> &[Member] {
    match &v.kind {
        Kind::Object(ms) => ms,
        Kind::Scalar => &[],
    }
}

/// The source text of `key` in the object at `path`, when it is a scalar.
pub fn get(src: &str, path: &[&str], key: &str) -> Option<String> {
    let root = parse(src)?;
    let obj = descend(&root, path)?;
    let m = members(obj).iter().find(|m| m.key == key)?;
    matches!(m.value.kind, Kind::Scalar).then(|| src[m.value.start..m.value.end].to_string())
}

/// The keys of the object at `path`, in order.
pub fn keys(src: &str, path: &[&str]) -> Vec<String> {
    parse(src)
        .as_ref()
        .and_then(|r| descend(r, path))
        .map(|o| members(o).iter().map(|m| m.key.clone()).collect())
        .unwrap_or_default()
}

/// Whether `src` is an object this reader understands.
pub fn readable(src: &str) -> bool {
    parse(src).is_some()
}

fn indent_of_line(src: &str, pos: usize) -> String {
    let line_start = src[..pos].rfind('\n').map_or(0, |i| i + 1);
    src[line_start..]
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect()
}

/// A member `"key": value`, wrapped in the objects for the rest of `path`, one level deeper each.
fn member_text(path: &[&str], key: &str, value: &str, indent: &str, step: &str) -> String {
    match path.split_first() {
        None => format!("\"{key}\": {value}"),
        Some((first, rest)) => {
            let inner = format!("{indent}{step}");
            format!(
                "\"{first}\": {{\n{inner}{}\n{indent}}}",
                member_text(rest, key, value, &inner, step)
            )
        }
    }
}

/// `src` with `key` in the object at `path` set to `value` (JSON text). A missing key is added
/// after the object's last member, and missing objects on the way are created. `None` when
/// `src` can't be read, or a scalar sits where an object has to be.
pub fn set(src: &str, path: &[&str], key: &str, value: &str) -> Option<String> {
    let root = parse(src)?;
    let mut at = &root;
    let mut depth = 0;
    for seg in path {
        match members(at).iter().find(|m| m.key == *seg) {
            Some(m) if matches!(m.value.kind, Kind::Object(_)) => {
                at = &m.value;
                depth += 1;
            }
            Some(_) => return None,
            None => break,
        }
    }
    let (rest, existing) = if depth == path.len() {
        (&path[..0], members(at).iter().find(|m| m.key == key))
    } else {
        (&path[depth..], None)
    };
    if let Some(m) = existing {
        if !matches!(m.value.kind, Kind::Scalar) {
            return None;
        }
        return Some(format!(
            "{}{value}{}",
            &src[..m.value.start],
            &src[m.value.end..]
        ));
    }
    // Add a member to `at`.
    let ms = members(at);
    let open_indent = indent_of_line(src, at.start);
    let step = "  ";
    let indent = ms
        .first()
        .map(|m| indent_of_line(src, m.value.start))
        .filter(|i| !i.is_empty())
        .unwrap_or_else(|| format!("{open_indent}{step}"));
    let text = member_text(rest, key, value, &indent, step);
    if let Some(last) = ms.last() {
        let mut p = Parser {
            s: src.as_bytes(),
            i: last.value.end,
        };
        p.skip();
        if src.as_bytes().get(p.i) == Some(&b',') {
            let at_comma = p.i + 1;
            Some(format!(
                "{}\n{indent}{text},{}",
                &src[..at_comma],
                &src[at_comma..]
            ))
        } else {
            Some(format!(
                "{},\n{indent}{text}{}",
                &src[..last.value.end],
                &src[last.value.end..]
            ))
        }
    } else {
        let inside = &src[at.start + 1..at.end - 1];
        if inside.trim().is_empty() {
            Some(format!(
                "{}\n{indent}{text}\n{open_indent}}}{}",
                &src[..at.start + 1],
                &src[at.end..]
            ))
        } else {
            Some(format!(
                "{}\n{indent}{text}{}",
                &src[..at.start + 1],
                &src[at.start + 1..]
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{
  "$schema": "https://supabase.com/schemas/config/v1.json",
  // The project.
  "project_id": "demo",
  "auth": {
    "enable_signup": true, // allow
    "minimum_password_length": 6,
    /* kept */
    "email": {
      "enable_confirmations": false
    },
    "external": {
      "apple": { "enabled": true, "client_id": "" }
    },
    "additional_redirect_urls": ["https://a", "// not a comment"]
  },
  "api": {}
}
"#;

    #[test]
    fn reads_values_and_keys_past_comments_and_arrays() {
        assert_eq!(
            get(FILE, &["auth"], "enable_signup").as_deref(),
            Some("true")
        );
        assert_eq!(
            get(FILE, &["auth", "email"], "enable_confirmations").as_deref(),
            Some("false")
        );
        assert_eq!(keys(FILE, &["auth", "external"]), ["apple"]);
        assert_eq!(get(FILE, &["auth"], "nothing"), None);
        assert!(keys(FILE, &["nothing"]).is_empty());
        assert!(readable(FILE));
        assert!(!readable("{ \"a\": "));
        assert!(!readable("[1]"));
    }

    #[test]
    fn a_value_is_replaced_and_nothing_else_changes() {
        let out = set(FILE, &["auth"], "minimum_password_length", "10").unwrap();
        assert_eq!(
            out,
            FILE.replace(
                "\"minimum_password_length\": 6",
                "\"minimum_password_length\": 10"
            )
        );
        let out = set(FILE, &["auth", "email"], "enable_confirmations", "true").unwrap();
        assert!(out.contains("\"enable_confirmations\": true\n"));
    }

    #[test]
    fn a_missing_key_goes_after_the_last_member_with_the_commas_right() {
        let out = set(FILE, &["auth", "email"], "secure_password_change", "true").unwrap();
        assert!(out.contains(
            "\"enable_confirmations\": false,\n      \"secure_password_change\": true\n    },"
        ));
        assert!(readable(&out));
        // An object that already ends in a comma keeps ending in one.
        let src = "{\n  \"a\": {\n    \"x\": 1,\n  },\n}\n";
        let out = set(src, &["a"], "y", "2").unwrap();
        assert_eq!(
            out,
            "{\n  \"a\": {\n    \"x\": 1,\n    \"y\": 2,\n  },\n}\n"
        );
    }

    #[test]
    fn missing_objects_are_created_and_empty_ones_filled() {
        let out = set(FILE, &["auth", "mfa", "totp"], "enroll_enabled", "true").unwrap();
        assert!(out.contains(
            "\"mfa\": {\n      \"totp\": {\n        \"enroll_enabled\": true\n      }\n    }"
        ));
        assert!(readable(&out));
        let out = set(FILE, &["functions", "hook"], "verify_jwt", "false").unwrap();
        assert!(out.contains("\"api\": {},\n  \"functions\": {\n    \"hook\": {\n      \"verify_jwt\": false\n    }\n  }\n}"));
        assert!(readable(&out));
        let out = set(FILE, &["api"], "enabled", "true").unwrap();
        assert!(out.contains("\"api\": {\n    \"enabled\": true\n  }"));
    }

    #[test]
    fn setting_twice_changes_nothing_the_second_time() {
        let once = set(FILE, &["auth", "email"], "secure_password_change", "true").unwrap();
        let twice = set(&once, &["auth", "email"], "secure_password_change", "true").unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn a_scalar_where_an_object_is_needed_is_refused() {
        assert_eq!(set(FILE, &["project_id"], "x", "1"), None);
        assert_eq!(set("not json", &["a"], "x", "1"), None);
    }
}
