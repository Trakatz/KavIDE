//! "JSON with comments" support (like VS Code's settings.json and theme files):
//! strips // and /* */ comments and trailing commas, then parses with serde_json.

use serde_json::Value;

pub fn strip(src: &str) -> String {
    let b = src.trim_start_matches('\u{feff}').as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == b'\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => {
                in_str = true;
                out.push(c);
                i += 1;
            }
            b'/' if i + 1 < b.len() && b[i + 1] == b'/' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < b.len() && b[i + 1] == b'*' => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    if b[i] == b'\n' {
                        out.push(b'\n'); // keep line numbers for errors
                    }
                    i += 1;
                }
                i += 2;
            }
            b',' => {
                // drop trailing comma before } or ]
                let mut j = i + 1;
                while j < b.len() && (b[j] as char).is_whitespace() {
                    j += 1;
                }
                // a comment may follow the comma
                if j < b.len() && (b[j] == b'}' || b[j] == b']') {
                    i += 1;
                } else if j + 1 < b.len() && b[j] == b'/' && (b[j + 1] == b'/' || b[j + 1] == b'*') {
                    // look past comments
                    let rest = strip(std::str::from_utf8(&b[j..]).unwrap_or(""));
                    let t = rest.trim_start();
                    if t.starts_with('}') || t.starts_with(']') {
                        i += 1;
                    } else {
                        out.push(c);
                        i += 1;
                    }
                } else {
                    out.push(c);
                    i += 1;
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

pub fn parse(src: &str) -> Result<Value, String> {
    let s = strip(src);
    if s.trim().is_empty() {
        return Ok(Value::Object(Default::default()));
    }
    serde_json::from_str(&s).map_err(|e| format!("{e}"))
}
