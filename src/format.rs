//! Code formatter (Shift+Alt+F / TUI Alt+Shift+F or :format).
//! Works on the code only: strings, comments and preprocessor lines stay as they are.
//! Steps: spaces (keywords, commas, operators) -> brace style -> indentation -> blank lines.

use crate::highlight::{self, Lang, Mode};
use crate::settings::Settings;

#[derive(Clone, Debug, PartialEq)]
pub enum BraceStyle {
    Keep,
    SameLine,
    NextLine,
}

#[derive(Clone, Debug)]
pub struct FormatOptions {
    pub brace_style: BraceStyle,
    pub space_after_keyword: bool,
    pub space_before_brace: bool,
    pub space_after_comma: bool,
    pub space_around_operators: bool,
    pub max_blank_lines: usize,
    pub trim_trailing: bool,
}

impl Default for FormatOptions {
    fn default() -> Self {
        FormatOptions { brace_style: BraceStyle::SameLine, space_after_keyword: true, space_before_brace: true, space_after_comma: true, space_around_operators: true, max_blank_lines: 1, trim_trailing: true }
    }
}

impl FormatOptions {
    pub fn from(s: &Settings) -> Self {
        FormatOptions {
            brace_style: match s.str("format.braceStyle").as_str() {
                "keep" => BraceStyle::Keep,
                "nextLine" => BraceStyle::NextLine,
                _ => BraceStyle::SameLine,
            },
            space_after_keyword: s.bool("format.spaceAfterKeywords"),
            space_before_brace: s.bool("format.spaceBeforeBraces"),
            space_after_comma: s.bool("format.spaceAfterCommas"),
            space_around_operators: s.bool("format.spaceAroundOperators"),
            max_blank_lines: s.int("format.maxBlankLines").max(0) as usize,
            trim_trailing: s.bool("format.trimTrailingWhitespace"),
        }
    }
}

/// Can this language be formatted?
pub fn supported(lang: &Lang) -> bool {
    (lang.c_like_braces && lang.mode == Mode::Code) || matches!(lang.mode, Mode::Json | Mode::Css)
}

/// The whole formatted text (unchanged when the language has no formatter).
pub fn format(text: &str, lang: &Lang, unit: &str, o: &FormatOptions) -> String {
    if !supported(lang) {
        return text.to_string();
    }
    let mut t = text.replace("\r\n", "\n");
    if lang.mode == Mode::Code {
        t = spacing(&t, lang, o);
        t = braces(&t, lang, o);
    }
    t = crate::document::format_braces(&t, lang, unit);
    blank_lines(&t, lang, o)
}

/// true for every byte that is code (not inside a string, comment or #preprocessor line).
fn code_mask(text: &str, lang: &Lang) -> Vec<bool> {
    let mut m = vec![true; text.len()];
    for sp in highlight::highlight(text, lang, false) {
        if matches!(sp.tok, crate::theme::Tok::String | crate::theme::Tok::Comment) {
            for b in m.iter_mut().take(sp.end.min(text.len())).skip(sp.start) {
                *b = false;
            }
        }
    }
    if matches!(lang.id, "c" | "cpp" | "csharp") {
        let mut pos = 0;
        for line in text.split('\n') {
            if line.trim_start().starts_with('#') {
                for b in m.iter_mut().skip(pos).take(line.len()) {
                    *b = false;
                }
            }
            pos += line.len() + 1;
        }
    }
    m
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$'
}

const KW_PAREN: &[&str] = &["if", "for", "foreach", "while", "switch", "catch", "synchronized", "using", "lock", "when", "elif", "elseif"];
const KW_BRACE: &[&str] = &["else", "try", "finally", "do"];
const AFTER_CLOSE: &[&str] = &["else", "catch", "finally", "while"];

/// Operators that get a space on both sides, longest first.
fn operators(lang: &str) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = vec![">>>=", "<<=", ">>=", "===", "!==", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^="];
    if !matches!(lang, "cpp" | "rust") {
        // C++ `T&& x` and Rust closures `|| ...` would look odd
        v.extend(["&&", "||"]);
    }
    if matches!(lang, "java" | "kotlin" | "rust" | "swift" | "scala" | "groovy") {
        v.push("->");
    }
    if matches!(lang, "javascript" | "typescript" | "csharp" | "dart" | "rust" | "scala" | "php") {
        v.push("=>");
    }
    if lang == "go" {
        v.push(":=");
    }
    v.push("=");
    v.sort_by_key(|s| std::cmp::Reverse(s.len()));
    v
}

fn spacing(text: &str, lang: &Lang, o: &FormatOptions) -> String {
    let code = code_mask(text, lang);
    let b = text.as_bytes();
    let n = b.len();
    let ops = operators(lang.id);
    let mut out: Vec<u8> = Vec::with_capacity(n + n / 8);
    let is_space = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r');
    let id = lang.id;
    // `<` `>` as comparison only where generics can't look like `x<y>` (C++ vector<int>, C# List<int>, TS f<number>)
    let cmp_ok = matches!(id, "java" | "kotlin" | "go" | "php" | "c" | "swift" | "scala" | "groovy");
    // `*` is also a pointer in these
    let star_ok = !matches!(id, "c" | "cpp" | "go" | "rust");
    // JS regex literals look like `/x/`
    let slash_ok = !matches!(id, "javascript" | "typescript");
    let mut gen_open = 0usize;
    let mut i = 0;
    while i < n {
        let c = b[i];
        if c == b'\n' || c == b';' {
            gen_open = 0;
        }
        if !code[i] {
            out.push(c);
            i += 1;
            continue;
        }
        if (c.is_ascii_alphabetic() || c == b'_') && (i == 0 || !is_ident(b[i - 1])) {
            let s = i;
            while i < n && is_ident(b[i]) {
                i += 1;
            }
            let w = &text[s..i];
            out.extend_from_slice(w.as_bytes());
            let next = b.get(i).copied();
            if o.space_after_keyword && next == Some(b'(') && KW_PAREN.contains(&w) {
                out.push(b' ');
            } else if o.space_before_brace && next == Some(b'{') && (KW_BRACE.contains(&w) || lang.id != "go") {
                // `class A{` -> `class A {` (Go's `[]int{1, 2}` stays)
                out.push(b' ');
            }
            continue;
        }
        if c == b'}' && o.space_before_brace {
            out.push(c);
            i += 1;
            let rest = &text[i..];
            if AFTER_CLOSE.iter().any(|k| rest.starts_with(k) && !rest.as_bytes().get(k.len()).map(|x| is_ident(*x)).unwrap_or(false)) {
                out.push(b' ');
            }
            continue;
        }
        if c == b')' && o.space_before_brace && b.get(i + 1) == Some(&b'{') && code.get(i + 1) == Some(&true) {
            out.extend_from_slice(b") ");
            i += 1;
            continue;
        }
        if (c == b',' || c == b';') && o.space_after_comma {
            out.push(c);
            i += 1;
            if let Some(&nx) = b.get(i) {
                let ok = !is_space(nx) && code.get(i) == Some(&true) && !(c == b';' && matches!(nx, b';' | b')' | b'}'));
                if ok {
                    out.push(b' ');
                }
            }
            continue;
        }
        if o.space_around_operators && b"=<>!+-*/%&|^:".contains(&c) {
            if let Some(op) = ops.iter().find(|op| text[i..].starts_with(**op) && (i..i + op.len()).all(|k| code[k])) {
                let prev = out.last().copied();
                // `..=` (Rust ranges), `==` after an operator char that was not matched, `<T>=`-like cases
                let glued = matches!(prev, Some(b'.') | Some(b'=') | Some(b'!') | Some(b'<') | Some(b'>') | Some(b'+') | Some(b'-') | Some(b'*') | Some(b'/') | Some(b'%') | Some(b'&') | Some(b'|') | Some(b'^') | Some(b':'));
                let after = b.get(i + op.len()).copied();
                let glued_after = *op == "=" && matches!(after, Some(b'='));
                if !glued && !glued_after {
                    if !matches!(prev, None | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'(')) {
                        out.push(b' ');
                    }
                    out.extend_from_slice(op.as_bytes());
                    i += op.len();
                    if let Some(a) = after {
                        if !is_space(a) {
                            out.push(b' ');
                        }
                    }
                    continue;
                }
            }
        }
        if o.space_around_operators && b"+-*/%<>".contains(&c) {
            let nx = b.get(i + 1).copied();
            let prev = out.last().copied();
            // `++` `--` `<<` `>>` stay as they are
            if nx == Some(c) {
                out.push(c);
                out.push(c);
                i += 2;
                if c == b'>' {
                    gen_open = gen_open.saturating_sub(2);
                }
                continue;
            }
            let operand_end = |x: Option<u8>| matches!(x, Some(ch) if is_ident(ch) || matches!(ch, b')' | b']' | b'"' | b'\''));
            // the operand before: right before it, or before the spaces
            let before = out.iter().rev().find(|ch| !matches!(ch, b' ' | b'\t')).copied();
            let binary = match c {
                b'<' | b'>' => {
                    let generic_start = c == b'<' && !matches!(nx, Some(ch) if ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, b'(' | b'-' | b' '));
                    if c == b'<' && generic_start {
                        gen_open += 1;
                        false
                    } else if c == b'>' && gen_open > 0 {
                        gen_open -= 1;
                        false
                    } else {
                        cmp_ok && operand_end(prev) && matches!(nx, Some(ch) if ch.is_ascii_alphanumeric() || matches!(ch, b'(' | b'-' | b'_'))
                    }
                }
                b'*' => star_ok && operand_end(before) && prev != Some(b'.') && nx != Some(b';'),
                b'/' => slash_ok && operand_end(before),
                b'+' | b'-' => {
                    // not the sign of `-1`, not `1e-5`
                    let exp = matches!(prev, Some(b'e') | Some(b'E')) && {
                        let k = out.len() - 1;
                        k > 0 && out[..k].iter().rev().take_while(|ch| ch.is_ascii_alphanumeric() || **ch == b'.' || **ch == b'_').all(|ch| ch.is_ascii_digit() || *ch == b'.' || *ch == b'_') && out[k - 1].is_ascii_digit()
                    };
                    operand_end(before) && !exp
                }
                _ => operand_end(before),
            };
            if binary {
                if !matches!(prev, None | Some(b' ') | Some(b'\t') | Some(b'\n')) {
                    out.push(b' ');
                }
                out.push(c);
                i += 1;
                if let Some(a) = nx {
                    if !is_space(a) {
                        out.push(b' ');
                    }
                }
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Last code byte of a line (byte index into the whole text), skipping trailing spaces.
fn last_code(line: &str, start: usize, code: &[bool]) -> Option<(usize, u8)> {
    let lb = line.as_bytes();
    let mut k = lb.len();
    while k > 0 && matches!(lb[k - 1], b' ' | b'\t' | b'\r') {
        k -= 1;
    }
    if k == 0 {
        return None;
    }
    let gi = start + k - 1;
    if code.get(gi) == Some(&true) {
        Some((k - 1, lb[k - 1]))
    } else {
        None
    }
}

fn braces(text: &str, lang: &Lang, o: &FormatOptions) -> String {
    if o.brace_style == BraceStyle::Keep {
        return text.to_string();
    }
    let code = code_mask(text, lang);
    let mut out: Vec<String> = Vec::new();
    let mut pos = 0;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        let trimmed = line.trim();
        let first = start + (line.len() - line.trim_start().len());
        let is_code = code.get(first) == Some(&true);
        match o.brace_style {
            BraceStyle::SameLine => {
                if trimmed == "{" && is_code {
                    // join a lone `{` to the line before it (blank lines between them go too)
                    if let Some(p) = out.iter().rposition(|l| !l.trim().is_empty()) {
                        let pt = out[p].trim_end().to_string();
                        let ends = pt.as_bytes().last().copied();
                        let joinable = !matches!(ends, Some(b';') | Some(b'{') | Some(b'}') | Some(b':') | Some(b',') | None) && !pt.contains("//") && !pt.trim_start().starts_with('#') && !pt.ends_with("*/");
                        if joinable {
                            let gap = if o.space_before_brace { " " } else { "" };
                            out[p] = format!("{pt}{gap}{{");
                            out.truncate(p + 1);
                            continue;
                        }
                    }
                }
                out.push(line.to_string());
            }
            BraceStyle::NextLine => {
                let indent = &line[..line.len() - line.trim_start().len()];
                let mut body = line.trim_end().to_string();
                // `} else {` -> `}` / `else {`
                if is_code && trimmed.starts_with('}') && trimmed.len() > 1 {
                    let rest = trimmed[1..].trim_start();
                    if AFTER_CLOSE.iter().any(|k| rest.starts_with(k)) && !rest.starts_with("while") {
                        out.push(format!("{indent}}}"));
                        body = format!("{indent}{rest}");
                    }
                }
                let bt = body.trim_end();
                if bt.ends_with('{') && bt.trim() != "{" && last_code(line, start, &code).map(|(_, c)| c == b'{').unwrap_or(false) {
                    let head = bt[..bt.len() - 1].trim_end();
                    let ht = head.trim();
                    let lambda_or_init = head.ends_with("->") || head.ends_with("=>") || head.ends_with('=') || head.ends_with(',') || head.ends_with('(') || head.ends_with('[') || head.ends_with("return");
                    if !lambda_or_init && !ht.is_empty() {
                        out.push(head.to_string());
                        out.push(format!("{indent}{{"));
                        continue;
                    }
                }
                out.push(body);
            }
            BraceStyle::Keep => out.push(line.to_string()),
        }
    }
    out.join("\n")
}

fn blank_lines(text: &str, lang: &Lang, o: &FormatOptions) -> String {
    let code = code_mask(text, lang);
    let mut out: Vec<String> = Vec::new();
    let mut blanks = 0usize;
    let mut pos = 0;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        // a line inside a multi-line string / text block stays exactly as it is
        let in_string = start > 0 && code.get(start - 1) == Some(&false) && code.get(start) != Some(&true);
        if in_string {
            out.push(line.to_string());
            blanks = 0;
            continue;
        }
        if line.trim().is_empty() {
            blanks += 1;
            if blanks > o.max_blank_lines {
                continue;
            }
            out.push(String::new());
            continue;
        }
        blanks = 0;
        out.push(if o.trim_trailing { line.trim_end().to_string() } else { line.to_string() });
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn java(src: &str, o: &FormatOptions) -> String {
        format(src, highlight::by_id("java"), "    ", o)
    }

    #[test]
    fn spaces() {
        let o = FormatOptions::default();
        let got = java("class A{\nvoid f(int a,int b){\nif(a==b){x=a+1;}else{y-=2;}\nfor(int i=0;i<n;i++){}\nString s=\"a=b,c\";// x=1,2\n}\n}", &o);
        assert_eq!(got, "class A {\n    void f(int a, int b) {\n        if (a == b) {x = a + 1;} else {y -= 2;}\n        for (int i = 0; i < n; i++) {}\n        String s = \"a=b,c\";// x=1,2\n    }\n}");
    }

    #[test]
    fn keeps_generics_signs_and_imports() {
        let o = FormatOptions::default();
        let src = "import java.util.*;\nclass A {\n    List<String> a = new ArrayList<>();\n    Map<String, List<Integer>> m = new HashMap<String, List<Integer>>();\n    int x = -1, y = a.size()-2*3, z = (x+1)/2;\n    double d = 1e-5;\n    boolean b = x>y && i<n;\n    String s = \"a\"+x+\"b\";\n    int k = i++ + --j;\n}";
        let got = java(src, &o);
        assert_eq!(got, "import java.util.*;\nclass A {\n    List<String> a = new ArrayList<>();\n    Map<String, List<Integer>> m = new HashMap<String, List<Integer>>();\n    int x = -1, y = a.size() - 2 * 3, z = (x + 1) / 2;\n    double d = 1e-5;\n    boolean b = x > y && i < n;\n    String s = \"a\" + x + \"b\";\n    int k = i++ + --j;\n}");
        assert_eq!(java(&got, &o), got);
        // C++ templates and pointers stay
        let cpp = format("int main() {\n    vector<int> v;\n    int *p = &x;\n    return a<b;\n}", highlight::by_id("cpp"), "    ", &o);
        assert_eq!(cpp, "int main() {\n    vector<int> v;\n    int *p = &x;\n    return a<b;\n}");
    }

    #[test]
    fn idempotent() {
        let o = FormatOptions::default();
        let a = java("class A {\n    int x = -1;\n    Runnable r = () -> {\n        go();\n    };\n}", &o);
        assert_eq!(java(&a, &o), a);
        assert!(a.contains("() -> {"));
    }

    #[test]
    fn brace_styles() {
        let mut o = FormatOptions::default();
        let allman = "class A\n{\n    void f()\n    {\n        if (x)\n        {\n            g();\n        }\n        else\n        {\n            h();\n        }\n    }\n}";
        assert_eq!(java(allman, &o), "class A {\n    void f() {\n        if (x) {\n            g();\n        }\n        else {\n            h();\n        }\n    }\n}");
        o.brace_style = BraceStyle::NextLine;
        let kr = "class A {\n    void f() {\n        if (x) {\n            g();\n        } else {\n            h();\n        }\n        Runnable r = () -> {\n        };\n    }\n}";
        assert_eq!(java(kr, &o), "class A\n{\n    void f()\n    {\n        if (x)\n        {\n            g();\n        }\n        else\n        {\n            h();\n        }\n        Runnable r = () -> {\n        };\n    }\n}");
    }

    #[test]
    fn blank_lines_collapse() {
        let o = FormatOptions::default();
        assert_eq!(java("class A {\n\n\n\n    int x;   \n}", &o), "class A {\n\n    int x;\n}");
    }
}
