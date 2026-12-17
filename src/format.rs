//! Code formatter (Shift+Alt+F in the window, Alt+F / :format in the terminal mode).
//! Works on the code only: strings, comments and preprocessor lines stay as they are.
//! Every language gets a fitting pass:
//! * brace languages (Java, C, JS, Go, PHP, PowerShell ...): spaces -> brace style -> indentation
//! * Python: spaces + indentation levels; Lua / Ruby: spaces + keyword blocks (`end`)
//! * Shell: if/fi, do/done, case/esac blocks; Batch / SQL: parentheses
//! * HTML / XML: tags; JSON / CSS: spaces + indentation; TOML, YAML, Dockerfile, Markdown: light fixes
//! Then trailing spaces and blank lines everywhere.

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

/// Can this language be formatted? (all of them: at least spaces and blank lines)
pub fn supported(_lang: &Lang) -> bool {
    true
}

/// Languages with `{ }` blocks.
fn brace_lang(lang: &Lang) -> bool {
    lang.mode == Mode::Code && (lang.c_like_braces || matches!(lang.id, "go" | "php" | "powershell")) && !matches!(lang.id, "ruby" | "shell" | "bat" | "sql" | "python" | "lua")
}

/// The whole formatted text.
pub fn format(text: &str, lang: &Lang, unit: &str, o: &FormatOptions) -> String {
    let fb = crate::document::format_braces;
    let mut t = text.replace("\r\n", "\n");
    if brace_lang(lang) {
        t = spacing(&t, lang, o);
        t = braces(&t, lang, o);
        t = fb(&t, lang, unit);
    } else {
        t = match lang.id {
            "python" => python_indent(&spacing(&t, lang, o), lang, unit),
            "lua" | "ruby" => keyword_indent(&spacing(&t, lang, o), lang, unit),
            "shell" => shell_indent(&t, lang, unit),
            "bat" => fb(&t, lang, unit),
            "sql" => fb(&spacing(&t, lang, o), lang, unit),
            "html" => markup_indent(&t, true, unit),
            "xml" => markup_indent(&t, false, unit),
            "json" => fb(&json_spacing(&t, lang, o), lang, unit),
            "css" => fb(&css_spacing(&t, lang, o), lang, unit),
            "toml" => toml_spacing(&t, lang, o),
            "yaml" => yaml_tabs(&t, unit),
            "dockerfile" => dockerfile(&t, unit),
            _ => t,
        };
    }
    blank_lines(&t, lang, o)
}

/// true for every byte that is code (not inside a string, comment or #preprocessor line).
fn code_mask(text: &str, lang: &Lang) -> Vec<bool> {
    let mut m = vec![true; text.len()];
    for sp in highlight::highlight(text, lang, false) {
        // CSS: `url(http://x)` is no `//` comment
        if lang.mode == Mode::Css && sp.tok == crate::theme::Tok::Comment && text[sp.start..].starts_with("//") && sp.start > 0 && text.as_bytes()[sp.start - 1] == b':' {
            continue;
        }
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

const KW_PAREN: &[&str] = &["if", "for", "foreach", "while", "switch", "catch", "synchronized", "using", "lock", "when", "elif", "elseif", "elsif", "unless", "until"];
const KW_BRACE: &[&str] = &["else", "try", "finally", "do"];
const AFTER_CLOSE: &[&str] = &["else", "catch", "finally", "while"];

/// Operators that get a space on both sides, longest first.
fn operators(lang: &str) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = vec![">>>=", "<<=", ">>=", "===", "!==", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "||=", "&&="];
    if matches!(lang, "python" | "ruby" | "javascript" | "typescript") {
        v.push("**=");
    }
    if lang == "python" {
        v.extend(["//=", "->", ":="]);
    }
    if matches!(lang, "csharp" | "javascript" | "typescript" | "dart" | "php" | "swift") {
        v.extend(["??=", "??"]);
    }
    if matches!(lang, "ruby" | "php") {
        v.push("<=>");
    }
    if lang == "lua" {
        v.push("~=");
    }
    if lang == "sql" {
        v.push("<>");
    }
    if !matches!(lang, "cpp" | "rust") {
        // C++ `T&& x` and Rust closures `|| ...` would look odd
        v.extend(["&&", "||"]);
    }
    if matches!(lang, "java" | "kotlin" | "rust" | "swift" | "scala" | "groovy") {
        v.push("->");
    }
    if matches!(lang, "javascript" | "typescript" | "csharp" | "dart" | "rust" | "scala" | "php" | "ruby") {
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
    let cmp_ok = matches!(id, "java" | "kotlin" | "go" | "php" | "c" | "swift" | "scala" | "groovy" | "python" | "lua" | "ruby" | "sql");
    // languages without `List<T>`
    let generics = !matches!(id, "python" | "lua" | "ruby" | "sql" | "php" | "powershell");
    // `*` is also a pointer in these
    let star_ok = !matches!(id, "c" | "cpp" | "go" | "rust" | "powershell");
    // regex literals look like `/x/`
    let slash_ok = !matches!(id, "javascript" | "typescript" | "ruby" | "powershell");
    // PowerShell: `Get-Item -Path *.txt` - `-` `*` `>` are no maths there
    let arith = id != "powershell";
    let mut gen_open = 0usize;
    let mut pdepth = 0i32;
    let mut i = 0;
    while i < n {
        let c = b[i];
        if c == b'\n' || c == b';' {
            gen_open = 0;
        }
        if code[i] {
            match c {
                b'(' => pdepth += 1,
                b')' => pdepth -= 1,
                _ => {}
            }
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
            } else if o.space_before_brace && next == Some(b'{') && (KW_BRACE.contains(&w) || lang.id != "go" || go_block_head(&out)) {
                // `class A{` -> `class A {` (Go's `[]int{1, 2}` stays)
                out.push(b' ');
            }
            continue;
        }
        if c == b'{' && o.space_before_brace && matches!(out.last(), Some(x) if x.is_ascii_digit()) {
            out.push(b' ');
        }
        // `->` (PHP, C, C++ members) and Go's `<-` stay together
        if (c == b'-' && b.get(i + 1) == Some(&b'>')) || (id == "go" && c == b'<' && b.get(i + 1) == Some(&b'-')) {
            if !ops.iter().any(|op| *op == "->" && c == b'-') {
                out.push(c);
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
        }
        // Python: no space before `:` (`if x :` -> `if x:`)
        if c == b':' && id == "python" && b.get(i + 1) != Some(&b'=') {
            while matches!(out.last(), Some(b' ') | Some(b'\t')) {
                out.pop();
            }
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
        if o.space_around_operators && b"=<>!+-*/%&|^:?~".contains(&c) {
            // Python keyword arguments `f(a=1)` stay without spaces
            let kwarg = id == "python" && pdepth > 0;
            if let Some(op) = ops.iter().find(|op| !(kwarg && **op == "=") && text[i..].starts_with(**op) && (i..i + op.len()).all(|k| code[k])) {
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
        if o.space_around_operators && arith && b"+-*/%<>".contains(&c) {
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
                    let generic_start = generics && c == b'<' && !matches!(nx, Some(ch) if ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, b'(' | b'-' | b' '));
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
                    // `puts -1` / `x -y`: a sign, not a minus
                    let sign = matches!(prev, Some(b' ') | Some(b'\t')) && !matches!(nx, Some(b' ') | Some(b'\t') | Some(b'\n'));
                    operand_end(before) && !exp && !sign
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

/// Go: is the current line an `if` / `for` / `switch` / `func` head? (there `x{` is a block, not a literal)
fn go_block_head(out: &[u8]) -> bool {
    let ls = out.iter().rposition(|c| *c == b'\n').map(|p| p + 1).unwrap_or(0);
    let line = String::from_utf8_lossy(&out[ls..]);
    let t = line.trim_start().trim_start_matches('}').trim_start();
    ["if ", "for ", "switch ", "select", "func ", "else"].iter().any(|k| t.starts_with(k))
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
    let md = lang.id == "markdown";
    // PEP 8: two blank lines around top-level functions and classes
    let max_blank = if lang.id == "python" { o.max_blank_lines.max(2) } else { o.max_blank_lines };
    let mut fence = false;
    let mut out: Vec<String> = Vec::new();
    let mut blanks = 0usize;
    let mut pos = 0;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        if md {
            let t = line.trim_start();
            if t.starts_with("```") || t.starts_with("~~~") {
                fence = !fence;
                out.push(line.trim_end().to_string());
                blanks = 0;
                continue;
            }
            if fence {
                out.push(line.to_string());
                continue;
            }
            // two trailing spaces are a line break in Markdown
            if o.trim_trailing && !line.trim().is_empty() && line.ends_with("  ") && !t.starts_with('#') {
                out.push(format!("{}  ", line.trim_end()));
                blanks = 0;
                continue;
            }
        }
        // a line inside a multi-line string / text block stays exactly as it is
        let in_string = start > 0 && code.get(start - 1) == Some(&false) && code.get(start) != Some(&true);
        if in_string {
            out.push(line.to_string());
            blanks = 0;
            continue;
        }
        if line.trim().is_empty() {
            blanks += 1;
            if blanks > max_blank {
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

// ------------------------------------------------------------------ shared helpers

fn unit_width(unit: &str) -> usize {
    if unit.contains('\t') { 4 } else { unit.len().max(1) }
}

/// Columns of a line's indentation (a tab counts up to the next multiple of `tab`).
fn indent_width(line: &str, tab: usize) -> usize {
    let mut w = 0;
    for c in line.chars() {
        match c {
            ' ' => w += 1,
            '\t' => w += tab - (w % tab),
            _ => break,
        }
    }
    w
}

/// Is this line (starting at byte `start`) inside a multi-line string or comment?
fn inside_string(code: &[bool], start: usize, line: &str) -> bool {
    let first = start + (line.len() - line.trim_start().len());
    start > 0 && code.get(start - 1) == Some(&false) && code.get(first) == Some(&false)
}

/// Does the line start with a comment / string (not with code)?
fn starts_non_code(code: &[bool], start: usize, line: &str) -> bool {
    let first = start + (line.len() - line.trim_start().len());
    code.get(first) == Some(&false)
}

/// What a token does to the indentation.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Open,
    Close,
    /// `else`: this line one level out, the next lines in again
    Mid,
    /// closes after the line (`;;` in shell)
    LateClose,
    Other,
}

/// One token applied to (current depth, depth of the line so far).
fn step(cur: &mut i32, line: &mut Option<i32>, a: Act) {
    match a {
        Act::Close => *cur -= 1,
        Act::Open => {
            line.get_or_insert(*cur);
            *cur += 1;
        }
        Act::Mid => {
            if line.is_none() {
                *cur -= 1;
                *line = Some(*cur);
                *cur += 1;
            }
        }
        Act::LateClose => {
            line.get_or_insert(*cur);
            *cur -= 1;
        }
        Act::Other => {
            line.get_or_insert(*cur);
        }
    }
}

/// The actions of one line: (depth of this line, depth after it).
fn apply_acts(depth: i32, acts: &[Act]) -> (i32, i32) {
    let mut cur = depth;
    let mut line: Option<i32> = None;
    for a in acts {
        step(&mut cur, &mut line, *a);
    }
    (line.unwrap_or(cur).max(0), cur.max(0))
}

/// Words and single symbols of the code part of a line: (text, byte offset in the line).
fn code_tokens<'a>(line: &'a str, start: usize, code: &[bool]) -> Vec<(&'a str, usize)> {
    let b = line.as_bytes();
    let mut v = Vec::new();
    let mut k = 0;
    while k < b.len() {
        if code.get(start + k) != Some(&true) {
            k += 1;
            continue;
        }
        let c = b[k];
        if c.is_ascii_alphabetic() || c == b'_' {
            let s = k;
            while k < b.len() && (b[k].is_ascii_alphanumeric() || b[k] == b'_' || b[k] == b'?' || b[k] == b'!') && code.get(start + k) == Some(&true) {
                k += 1;
            }
            v.push((&line[s..k], s));
            continue;
        }
        if !c.is_ascii_whitespace() {
            v.push((&line[k..k + 1], k));
        }
        k += 1;
    }
    v
}

fn bracket_act(t: &str) -> Option<Act> {
    match t {
        "(" | "[" | "{" => Some(Act::Open),
        ")" | "]" | "}" => Some(Act::Close),
        _ => None,
    }
}

// ------------------------------------------------------------------ Python

fn python_indent(text: &str, lang: &Lang, unit: &str) -> String {
    let code = code_mask(text, lang);
    let uw = unit_width(unit);
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<usize> = vec![0];
    let mut bracket = 0i32;
    let mut cont = false;
    let mut shift: isize = 0;
    let mut opened = false;
    let mut pos = 0;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }
        if inside_string(&code, start, line) {
            out.push(line.to_string());
            continue;
        }
        let w = indent_width(line, 8);
        if bracket > 0 || cont {
            // continuation line: keep its alignment, moved like its statement
            let nw = (w as isize + shift).max(0) as usize;
            out.push(format!("{}{}", " ".repeat(nw), trimmed));
        } else if starts_non_code(&code, start, line) {
            // a comment line: at the level of the code around it
            let top = *stack.last().unwrap_or(&0);
            let lvl = if w > top {
                if opened { stack.len() } else { stack.len() - 1 }
            } else {
                stack.iter().filter(|s| **s <= w).count().max(1) - 1
            };
            out.push(format!("{}{}", unit.repeat(lvl), trimmed));
            continue;
        } else {
            while stack.len() > 1 && w < *stack.last().unwrap() {
                stack.pop();
            }
            if w > *stack.last().unwrap() {
                stack.push(w);
            }
            let lvl = stack.len() - 1;
            shift = (lvl * uw) as isize - w as isize;
            out.push(format!("{}{}", unit.repeat(lvl), trimmed));
        }
        // brackets and `\` decide whether the next line continues this one
        let mut last = 0u8;
        for (k, c) in line.bytes().enumerate() {
            if code.get(start + k) != Some(&true) {
                continue;
            }
            match c {
                b'(' | b'[' | b'{' => bracket += 1,
                b')' | b']' | b'}' => bracket = (bracket - 1).max(0),
                _ => {}
            }
            if !c.is_ascii_whitespace() {
                last = c;
            }
        }
        cont = last == b'\\';
        if bracket == 0 && !cont {
            opened = last == b':';
        }
    }
    out.join("\n")
}

// ------------------------------------------------------------------ Lua / Ruby (`end` blocks)

fn keyword_indent(text: &str, lang: &Lang, unit: &str) -> String {
    let ruby = lang.id == "ruby";
    let code = code_mask(text, lang);
    let endless = regex::Regex::new(r"^\s*def\s+[\w.?!]+(\([^)]*\))?\s+=\s|^\s*def\s+[\w.?!]+\([^)]*\)\s*=\s").unwrap();
    let mut out: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut pos = 0;
    let mut cont_extra = false;
    let mut stop = false;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        let trimmed = line.trim();
        if stop || (ruby && trimmed == "__END__") {
            stop = true;
            out.push(line.to_string());
            continue;
        }
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }
        if inside_string(&code, start, line) {
            out.push(line.to_string());
            continue;
        }
        let toks = code_tokens(line, start, &code);
        let lb = line.as_bytes();
        let first_word = toks.first().map(|t| t.0).unwrap_or("");
        let loop_line = ruby && matches!(first_word, "while" | "until" | "for");
        let mut acts = Vec::new();
        for (ti, &(t, off)) in toks.iter().enumerate() {
            if let Some(a) = bracket_act(t) {
                acts.push(a);
                continue;
            }
            // `x.end`, `obj:end`, `if: 1` are no keywords
            let before = if off > 0 { lb[off - 1] } else { b' ' };
            let after = lb.get(off + t.len()).copied().unwrap_or(b' ');
            let after2 = lb.get(off + t.len() + 1).copied().unwrap_or(b' ');
            if before == b'.' || (before == b':' && (!ruby || (off > 1 && lb[off - 2] == b':'))) || (ruby && after == b':' && after2 != b':') {
                acts.push(Act::Other);
                continue;
            }
            let first = ti == 0;
            let a = if ruby {
                let prev_sig = line[..off].trim_end().as_bytes().last().copied();
                let stmt_start = first || matches!(prev_sig, Some(b'=') | Some(b'(') | Some(b'[') | Some(b','));
                match t {
                    "def" if endless.is_match(line) => Act::Other,
                    "def" | "class" | "module" | "begin" | "case" => Act::Open,
                    "do" if !loop_line => Act::Open,
                    "if" | "unless" | "while" | "until" | "for" if stmt_start => Act::Open,
                    "else" | "elsif" | "when" | "in" | "rescue" | "ensure" if first => Act::Mid,
                    "end" => Act::Close,
                    _ => Act::Other,
                }
            } else {
                match t {
                    "function" | "then" | "do" | "repeat" => Act::Open,
                    "end" | "until" | "elseif" => Act::Close,
                    "else" => Act::Mid,
                    _ => Act::Other,
                }
            };
            acts.push(a);
        }
        if acts.is_empty() {
            acts.push(Act::Other);
        }
        let (l, after) = if starts_non_code(&code, start, line) { (depth, depth) } else { apply_acts(depth, &acts) };
        let extra = if cont_extra { 1 } else { 0 };
        out.push(format!("{}{}", unit.repeat((l + extra) as usize), trimmed));
        depth = after;
        cont_extra = ruby && line.trim_end().ends_with('\\');
    }
    out.join("\n")
}

// ------------------------------------------------------------------ Shell

/// Splits the code part of a shell line into words and operators; stops at a `#` comment.
fn shell_tokens(line: &str, start: usize, code: &[bool]) -> Vec<String> {
    let b = line.as_bytes();
    let mut toks: Vec<String> = Vec::new();
    let mut k = 0;
    while k < b.len() {
        if code.get(start + k) != Some(&true) {
            let s = k;
            while k < b.len() && code.get(start + k) != Some(&true) {
                k += 1;
            }
            if line[s..k].trim_start().starts_with('#') {
                break;
            }
            // a quoted string: one word
            toks.push("\"".into());
            continue;
        }
        let c = b[k];
        if c == b' ' || c == b'\t' {
            k += 1;
            continue;
        }
        if c == b'#' && (k == 0 || matches!(b[k - 1], b' ' | b'\t' | b';')) {
            break;
        }
        if c == b';' && matches!(b.get(k + 1), Some(b';') | Some(b'&')) {
            let n = if b.get(k + 1) == Some(&b';') && b.get(k + 2) == Some(&b'&') { 3 } else { 2 };
            toks.push(";;".into());
            k += n;
            continue;
        }
        if c == b'$' && matches!(b.get(k + 1), Some(b'(') | Some(b'{')) {
            toks.push(line[k..k + 2].to_string());
            k += 2;
            continue;
        }
        if b";&|()".contains(&c) {
            let n = if c != b'(' && c != b')' && b.get(k + 1) == Some(&c) { 2 } else { 1 };
            toks.push(line[k..k + n].to_string());
            k += n;
            continue;
        }
        let s = k;
        while k < b.len() && code.get(start + k) == Some(&true) && !b" \t;&|()".contains(&b[k]) && !(b[k] == b'$' && matches!(b.get(k + 1), Some(b'(') | Some(b'{'))) {
            k += 1;
        }
        toks.push(line[s..k].to_string());
    }
    toks
}

fn shell_indent(text: &str, lang: &Lang, unit: &str) -> String {
    let code = code_mask(text, lang);
    let here = regex::Regex::new(r#"<<(-?)\s*['"]?([A-Za-z_][A-Za-z0-9_]*)['"]?"#).unwrap();
    let mut out: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut case_stack: Vec<i32> = Vec::new();
    let mut heredoc: Option<(String, bool)> = None;
    let mut cont = false;
    let mut pos = 0;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        if let Some((term, dash)) = heredoc.clone() {
            out.push(line.to_string());
            let l = if dash { line.trim_start_matches('\t') } else { line };
            if l.trim_end() == term {
                heredoc = None;
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }
        if inside_string(&code, start, line) {
            out.push(line.to_string());
            continue;
        }
        let toks = shell_tokens(line, start, &code);
        let mut cmd_pos = !cont;
        let mut case_pending = false;
        let mut paren = 0i32;
        let mut line_depth: Option<i32> = None;
        let mut cur = depth;
        for t in &toks {
            let t = t.as_str();
            let mut act = Act::Other;
            let mut next_cmd = false;
            match t {
                ";" | "&&" | "||" | "|" | "&" | "!" => next_cmd = true,
                "(" | "$(" => {
                    act = Act::Open;
                    paren += 1;
                    next_cmd = true;
                }
                ")" => {
                    if paren > 0 {
                        paren -= 1;
                        act = Act::Close;
                    } else if case_stack.last().map(|d| cur == d + 1).unwrap_or(false) {
                        // `pattern)` in a case
                        act = Act::Open;
                    } else {
                        act = Act::Close;
                    }
                    next_cmd = true;
                }
                ";;" => {
                    act = Act::LateClose;
                    next_cmd = true;
                }
                "in" if case_pending => {
                    case_pending = false;
                    case_stack.push(cur);
                    act = Act::Open;
                }
                _ if cmd_pos => match t {
                    "then" | "do" | "{" => {
                        act = Act::Open;
                        next_cmd = true;
                    }
                    "else" => {
                        act = Act::Mid;
                        next_cmd = true;
                    }
                    "elif" => {
                        act = Act::Close;
                        next_cmd = true;
                    }
                    "fi" | "done" | "}" => act = Act::Close,
                    "esac" => {
                        if let Some(d) = case_stack.pop() {
                            cur = d;
                            line_depth.get_or_insert(cur);
                            cmd_pos = false;
                            continue;
                        }
                        act = Act::Close;
                    }
                    "if" | "while" | "until" | "time" => next_cmd = true,
                    "case" => case_pending = true,
                    _ => {}
                },
                _ => {}
            }
            step(&mut cur, &mut line_depth, act);
            cmd_pos = next_cmd;
        }
        // cat <<EOF ... EOF: the lines up to the marker stay exactly as they are
        if let Some(m) = here.find(line) {
            if code.get(start + m.start()) == Some(&true) && !line[m.start()..].starts_with("<<<") {
                if let Some(cap) = here.captures(&line[m.start()..]) {
                    heredoc = Some((cap[2].to_string(), &cap[1] == "-"));
                }
            }
        }
        let ld = line_depth.unwrap_or(cur).max(0);
        let extra = if cont { 1 } else { 0 };
        out.push(format!("{}{}", unit.repeat((ld + extra) as usize), trimmed));
        depth = cur.max(0);
        let last = line.trim_end();
        cont = last.ends_with('\\') && code.get(start + last.len() - 1) == Some(&true);
    }
    out.join("\n")
}

// ------------------------------------------------------------------ HTML / XML

const VOID_TAGS: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
/// Opening the key closes an open sibling from the list (HTML lets you leave out `</li>` ...).
const AUTO_CLOSE: &[(&str, &[&str])] = &[
    ("li", &["li"]),
    ("p", &["p"]),
    ("td", &["td", "th"]),
    ("th", &["td", "th"]),
    ("tr", &["tr", "td", "th"]),
    ("option", &["option"]),
    ("dt", &["dt", "dd"]),
    ("dd", &["dt", "dd"]),
];

#[derive(Clone, PartialEq)]
enum MState {
    Text,
    /// inside `<tag ...` over several lines: (name, depth of the tag, open quote)
    Tag(String, usize, Option<u8>),
    Comment(&'static str),
    /// <script> <style>: lines kept relative to each other; <pre> <textarea>: verbatim
    Raw(String),
}

fn markup_indent(text: &str, html: bool, unit: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut st = MState::Text;
    let mut raw: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        let trimmed = line.trim();
        if let MState::Raw(name) = st.clone() {
            let close = format!("</{name}");
            let low = trimmed.to_ascii_lowercase();
            if low.starts_with(&close) {
                // the raw block ends: re-indent it as a whole, then handle this line normally
                if name == "pre" || name == "textarea" {
                    // the line with </pre> is still part of the text
                    out.extend(raw.drain(..).map(|s| s.to_string()));
                    out.push(line.to_string());
                    if let Some(p) = stack.iter().rposition(|t| *t == name) {
                        stack.truncate(p);
                    }
                    st = MState::Text;
                    continue;
                } else {
                    let min = raw.iter().filter(|l| !l.trim().is_empty()).map(|l| indent_width(l, 4)).min().unwrap_or(0);
                    let base = unit.repeat(stack.len());
                    for l in raw.drain(..) {
                        if l.trim().is_empty() {
                            out.push(String::new());
                        } else {
                            out.push(format!("{base}{}{}", " ".repeat(indent_width(l, 4) - min), l.trim()));
                        }
                    }
                }
                st = MState::Text;
            } else {
                raw.push(line);
                if low.contains(&close) {
                    // closed at the end of a content line: `foo();</script>`
                    out.extend(raw.drain(..).map(|s| s.to_string()));
                    if let Some(p) = stack.iter().rposition(|t| *t == name) {
                        stack.truncate(p);
                    }
                    st = MState::Text;
                }
                continue;
            }
        }
        if let MState::Comment(end) = st {
            out.push(line.to_string());
            if line.contains(end) {
                st = MState::Text;
            }
            continue;
        }
        if trimmed.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line_depth: Option<usize> = None;
        if let MState::Tag(_, d, _) = &st {
            line_depth = Some(d + 1);
        }
        let b = trimmed.as_bytes();
        let mut k = 0;
        while k < b.len() {
            match st.clone() {
                MState::Comment(end) => {
                    if let Some(p) = trimmed[k..].find(end) {
                        k += p + end.len();
                        st = MState::Text;
                    } else {
                        k = b.len();
                    }
                }
                MState::Tag(name, d, quote) => {
                    let c = b[k];
                    k += 1;
                    if let Some(q) = quote {
                        if c == q {
                            st = MState::Tag(name, d, None);
                        }
                        continue;
                    }
                    if c == b'"' || c == b'\'' {
                        st = MState::Tag(name, d, Some(c));
                    } else if c == b'>' {
                        let self_close = k >= 2 && b[k - 2] == b'/';
                        st = MState::Text;
                        let special = name.starts_with('!') || name.starts_with('?');
                        if !self_close && !special && !(html && VOID_TAGS.contains(&name.as_str())) {
                            stack.push(name.clone());
                            if html && matches!(name.as_str(), "script" | "style" | "pre" | "textarea") {
                                let close = format!("</{name}");
                                match trimmed[k..].to_ascii_lowercase().find(&close) {
                                    Some(p) => k += p,
                                    None => {
                                        st = MState::Raw(name);
                                        k = b.len();
                                    }
                                }
                            }
                        }
                    }
                }
                MState::Text | MState::Raw(_) => {
                    let c = b[k];
                    let rest = &trimmed[k..];
                    if rest.starts_with("<!--") {
                        line_depth.get_or_insert(stack.len());
                        st = MState::Comment("-->");
                        k += 4;
                    } else if rest.starts_with("<![CDATA[") {
                        line_depth.get_or_insert(stack.len());
                        st = MState::Comment("]]>");
                        k += 9;
                    } else if c == b'<' && b.get(k + 1) == Some(&b'/') {
                        let e = rest.find('>').map(|p| k + p).unwrap_or(b.len());
                        let mut name = trimmed[k + 2..e].trim().to_string();
                        if html {
                            name = name.to_ascii_lowercase();
                        }
                        if let Some(p) = stack.iter().rposition(|t| *t == name) {
                            stack.truncate(p);
                        }
                        k = (e + 1).min(b.len());
                    } else if c == b'<' && matches!(b.get(k + 1), Some(x) if x.is_ascii_alphabetic() || *x == b'!' || *x == b'?' || *x == b'_') {
                        let s = k + 1;
                        let mut e = s + 1;
                        while e < b.len() && !b" \t>/".contains(&b[e]) {
                            e += 1;
                        }
                        let mut name = trimmed[s..e].to_string();
                        if html {
                            name = name.to_ascii_lowercase();
                            if let Some((_, closes)) = AUTO_CLOSE.iter().find(|(t, _)| *t == name) {
                                if stack.last().map(|t| closes.contains(&t.as_str())).unwrap_or(false) {
                                    stack.pop();
                                }
                            }
                        }
                        line_depth.get_or_insert(stack.len());
                        st = MState::Tag(name, stack.len(), None);
                        k = e;
                    } else {
                        if !c.is_ascii_whitespace() {
                            line_depth.get_or_insert(stack.len());
                        }
                        k += 1;
                    }
                }
            }
        }
        let d = line_depth.unwrap_or(stack.len());
        out.push(format!("{}{}", unit.repeat(d), trimmed));
    }
    // an unclosed <script> / <pre> at the end: keep as is
    out.extend(raw.drain(..).map(|s| s.to_string()));
    out.join("\n")
}

// ------------------------------------------------------------------ JSON / CSS / TOML / YAML / Dockerfile

fn json_spacing(text: &str, lang: &Lang, o: &FormatOptions) -> String {
    let code = code_mask(text, lang);
    let b = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len() + b.len() / 8);
    for (i, &c) in b.iter().enumerate() {
        out.push(c);
        if code[i] && (c == b':' || (c == b',' && o.space_after_comma)) {
            if let Some(&nx) = b.get(i + 1) {
                if !nx.is_ascii_whitespace() && !matches!(nx, b']' | b'}') {
                    out.push(b' ');
                }
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// `color:red` -> `color: red` (only in declarations, `a:hover {` stays), `a{` -> `a {`, commas.
fn css_spacing(text: &str, lang: &Lang, o: &FormatOptions) -> String {
    let code = code_mask(text, lang);
    let b = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len() + b.len() / 8);
    let mut oc: Vec<bool> = Vec::with_capacity(b.len());
    let mut seg = 0usize;
    let mut depth = 0i32;
    fn fix(out: &mut Vec<u8>, oc: &mut Vec<bool>, seg: usize) {
        for k in seg..out.len() {
            if out[k] == b':' && oc[k] {
                let prev_colon = k > 0 && out[k - 1] == b':';
                let next = out.get(k + 1).copied();
                if !prev_colon && next != Some(b':') && !matches!(next, Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | None) {
                    out.insert(k + 1, b' ');
                    oc.insert(k + 1, true);
                }
                return;
            }
        }
    }
    for (i, &c) in b.iter().enumerate() {
        if !code[i] {
            out.push(c);
            oc.push(false);
            continue;
        }
        match c {
            b'{' => {
                if o.space_before_brace && matches!(out.last(), Some(x) if !x.is_ascii_whitespace() && *x != b'#' && *x != b'$' && *x != b'@') {
                    out.push(b' ');
                    oc.push(true);
                }
                out.push(c);
                oc.push(true);
                depth += 1;
                if matches!(b.get(i + 1), Some(x) if !x.is_ascii_whitespace() && *x != b'}') {
                    out.push(b' ');
                    oc.push(true);
                }
                seg = out.len();
            }
            b';' | b'}' => {
                if depth > 0 {
                    fix(&mut out, &mut oc, seg);
                }
                if c == b'}' && matches!(out.last(), Some(x) if !x.is_ascii_whitespace() && *x != b'{' && *x != b'}') {
                    out.push(b' ');
                    oc.push(true);
                }
                out.push(c);
                oc.push(true);
                if c == b'}' {
                    depth -= 1;
                }
                if c == b';' && matches!(b.get(i + 1), Some(x) if !x.is_ascii_whitespace() && *x != b'}') {
                    out.push(b' ');
                    oc.push(true);
                }
                seg = out.len();
            }
            b',' if o.space_after_comma => {
                out.push(c);
                oc.push(true);
                if let Some(&nx) = b.get(i + 1) {
                    if !nx.is_ascii_whitespace() {
                        out.push(b' ');
                        oc.push(true);
                    }
                }
            }
            _ => {
                out.push(c);
                oc.push(true);
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// `key=value` -> `key = value`
fn toml_spacing(text: &str, lang: &Lang, o: &FormatOptions) -> String {
    if !o.space_around_operators {
        return text.to_string();
    }
    let code = code_mask(text, lang);
    let mut out = Vec::new();
    let mut pos = 0;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('[') || t.starts_with('#') || inside_string(&code, start, line) {
            out.push(line.to_string());
            continue;
        }
        let eq = line.bytes().enumerate().position(|(k, c)| c == b'=' && code.get(start + k) == Some(&true));
        match eq {
            Some(e) if !line[..e].trim().is_empty() && line.as_bytes().get(e + 1) != Some(&b'=') => {
                let indent = &line[..line.len() - t.len()];
                out.push(format!("{indent}{} = {}", line[..e].trim(), line[e + 1..].trim_start()));
            }
            _ => out.push(line.to_string()),
        }
    }
    out.join("\n")
}

/// YAML must not be indented with tabs.
fn yaml_tabs(text: &str, unit: &str) -> String {
    let sp = if unit.contains('\t') { "  ".to_string() } else { unit.to_string() };
    text.split('\n')
        .map(|l| {
            let n = l.len() - l.trim_start_matches([' ', '\t']).len();
            let lead = &l[..n];
            if lead.contains('\t') { format!("{}{}", lead.replace('\t', &sp), &l[n..]) } else { l.to_string() }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const DOCKER: &[&str] = &[
    "from", "run", "cmd", "label", "expose", "env", "add", "copy", "entrypoint", "volume", "user", "workdir", "arg", "onbuild", "stopsignal", "healthcheck", "shell", "maintainer",
];

/// Instructions in capitals, `\` continuation lines indented once.
fn dockerfile(text: &str, unit: &str) -> String {
    let mut out = Vec::new();
    let mut cont = false;
    for line in text.split('\n') {
        let t = line.trim();
        if t.is_empty() {
            out.push(String::new());
            continue;
        }
        if cont {
            out.push(format!("{unit}{t}"));
        } else if t.starts_with('#') {
            out.push(t.to_string());
        } else {
            let (w, rest) = t.split_at(t.find(char::is_whitespace).unwrap_or(t.len()));
            if DOCKER.contains(&w.to_ascii_lowercase().as_str()) {
                out.push(format!("{}{}", w.to_ascii_uppercase(), rest));
            } else {
                out.push(t.to_string());
            }
        }
        cont = t.ends_with('\\');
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

    #[test]
    fn all_languages() {
        let o = FormatOptions::default();
        let cases: &[(&str, &str)] = &[
            ("python", "import os\nclass A:\n  def f(self,a,b=2):\n        x=a+b*2\n        if x>3 :\n                return x\n        # note\n        y = f(a,\n              b)\n        return [1,2]\n\n\n\n\ndef g(**kw):\n   s = \"\"\"\n  keep\n   \"\"\"\n   return s\n"),
            ("lua", "local function f(a,b)\nif a>b then\nreturn a\nelseif a==b then\nreturn 0\nelse\nfor i=1,3 do\nprint(i)\nend\nend\nend\nlocal t = {\nx=1,\n}\nrepeat\nx=x-1\nuntil x<0\n"),
            ("ruby", "class Dog < Animal\ndef bark(n)\nif n > 1\nputs 'woof' * n\nelsif n == 1\nputs 'woof'\nelse\nputs -1\nend\n[1,2].each do |x|\nputs x\nend\nreturn if n.nil?\nend\ndef ok? = true\ncase x\nwhen 1\nputs 1\nelse\nputs 2\nend\nend\n"),
            ("shell", "#!/bin/bash\nif [ -f x ]; then\necho \"yes then\"\nelif [ -d x ]; then\necho dir\nelse\necho no\nfi\nfor f in *.txt; do\nwhile read l; do\necho $l\ndone < $f\ndone\ncase $1 in\nstart)\necho go\n;;\n*)\necho usage\n;;\nesac\nf() {\nlocal a=1\n}\ncat <<EOF\n  keep  me\nEOF\necho done\n"),
            ("html", "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<style>\n  body { color: red; }\n    p { x: y; }\n</style>\n</head>\n<body>\n<ul>\n<li>one\n<li>two</li>\n</ul>\n<div class=\"a\"\nid=\"b\">\n<p>text<br>more</p>\n<!-- a\n  comment -->\n<pre>\n  keep\n</pre>\n<script>\nif (a) {\n  b();\n}\n</script>\n</div>\n</body>\n</html>\n"),
            ("xml", "<?xml version=\"1.0\"?>\n<project>\n<dependencies>\n<dependency>\n<groupId>a</groupId>\n<empty/>\n</dependency>\n</dependencies>\n</project>\n"),
            ("json", "{\n\"a\":1,\"b\":[1,2,3],\n\"c\":{\"d\":\"x:y,z\"}\n}\n"),
            ("css", "a:hover,b{color:red;margin:0 auto}\n@media (max-width:600px){\n.x{background:url(http://a/b.png)}\n}\n"),
            ("toml", "[package]\nname=\"kav\"\nversion = \"1\"\n"),
            ("yaml", "a:\n\tb: 1\n  c: 2   \n"),
            ("dockerfile", "from ubuntu\nrun apt-get update && \\\napt-get install x\n"),
            ("markdown", "# Title   \nline with break  \n\n\n\n```\n  code   \n\n\n\n```\n"),
            ("bat", "@echo off\nif exist x (\necho yes\n) else (\necho no\n)\nset a=1\n"),
            ("sql", "SELECT a,b FROM t WHERE x=1 AND y<>2 AND z IN (\n1,2)\n"),
            ("powershell", "function Get-X($a=1){\nif($a -gt 1){\nGet-ChildItem -Path *.txt | ForEach-Object{ $_ }\n}\n}\n"),
            ("php", "<?php\nfunction f($a){\nif($a>1){\nreturn $a->b;\n}\n}\n"),
            ("go", "func main(){\nx:=1\nif x>0{\nfmt.Println(x)\n}\n}\n"),
            ("plaintext", "hello   \n\n\n\nworld\n"),
        ];
        for (id, src) in cases {
            let got = format(src, highlight::by_id(id), "    ", &o);
            assert_eq!(format(&got, highlight::by_id(id), "    ", &o), got, "{id} not idempotent");
        }
    }

    #[test]
    fn language_details() {
        let o = FormatOptions::default();
        let f = |id: &str, src: &str| format(src, highlight::by_id(id), "    ", &o);
        assert_eq!(f("php", "<?php\nfunction f($a){\nreturn $a->b;\n}"), "<?php\nfunction f($a) {\n    return $a->b;\n}");
        assert_eq!(f("go", "func main(){\nif x>0{\nch<-x\n}\n}"), "func main() {\n    if x > 0 {\n        ch<-x\n    }\n}");
        assert_eq!(f("python", "def f(a,b=2) :\n  if a>b :\n        return a\n  return b"), "def f(a, b=2):\n    if a > b:\n        return a\n    return b");
        assert_eq!(f("lua", "if a then\nb()\nelse\nc()\nend"), "if a then\n    b()\nelse\n    c()\nend");
        assert_eq!(f("ruby", "def a\nputs -1\nx = 1 if y\nend"), "def a\n    puts -1\n    x = 1 if y\nend");
        assert_eq!(f("shell", "case $1 in\na)\necho a\n;;\nesac\na=1"), "case $1 in\n    a)\n        echo a\n        ;;\nesac\na=1");
        assert_eq!(f("powershell", "Get-ChildItem -Path *.txt"), "Get-ChildItem -Path *.txt");
        assert_eq!(f("css", "a{color:red}"), "a { color: red }");
        assert_eq!(f("html", "<ul>\n<li>a\n<li>b\n</ul>"), "<ul>\n    <li>a\n    <li>b\n</ul>");
    }
}
