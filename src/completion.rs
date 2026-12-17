//! Autocompletion: Java-aware (members after '.', types, locals, imports, snippets, auto-import)
//! plus keyword/word/snippet completion for every other language.

use crate::highlight::Lang;
use crate::java::{self, ClassInfo, JavaIndex, MemberKind, SourceInfo};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CKind {
    Method,
    Field,
    Variable,
    Class,
    Interface,
    Enum,
    Keyword,
    Snippet,
    Module,
    Constant,
    Text,
}

impl CKind {
    pub fn icon(self) -> &'static str {
        use crate::icons::*;
        match self {
            CKind::Method => SYMBOL_METHOD,
            CKind::Field => SYMBOL_FIELD,
            CKind::Variable => SYMBOL_VARIABLE,
            CKind::Class => SYMBOL_CLASS,
            CKind::Interface => SYMBOL_INTERFACE,
            CKind::Enum => SYMBOL_ENUM,
            CKind::Keyword => SYMBOL_KEYWORD,
            CKind::Snippet => SYMBOL_SNIPPET,
            CKind::Module => SYMBOL_NAMESPACE,
            CKind::Constant => SYMBOL_CONSTANT,
            CKind::Text => SYMBOL_TEXT,
        }
    }
    pub fn color(self) -> egui::Color32 {
        use egui::Color32;
        match self {
            CKind::Method => Color32::from_rgb(0xb1, 0x80, 0xd7),
            CKind::Field | CKind::Variable => Color32::from_rgb(0x75, 0xbe, 0xff),
            CKind::Class | CKind::Enum => Color32::from_rgb(0xee, 0x9d, 0x28),
            CKind::Interface => Color32::from_rgb(0x75, 0xbe, 0xff),
            CKind::Constant => Color32::from_rgb(0x75, 0xbe, 0xff),
            CKind::Module => Color32::from_rgb(0xcc, 0xcc, 0xcc),
            CKind::Keyword | CKind::Snippet | CKind::Text => Color32::from_rgb(0xcc, 0xcc, 0xcc),
        }
    }
    fn rank(self) -> i32 {
        match self {
            CKind::Variable => 0,
            CKind::Field | CKind::Method => 1,
            CKind::Snippet => 2,
            CKind::Keyword => 3,
            CKind::Class | CKind::Interface | CKind::Enum => 4,
            CKind::Constant => 2,
            CKind::Module => 5,
            CKind::Text => 6,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    pub kind: CKind,
    pub detail: String,
    /// Text to insert; "$0" marks the final cursor position.
    pub insert: String,
    pub filter: String,
    pub import: Option<String>,
    pub score: i32,
    /// matched char positions in label (for highlighting)
    pub matches: Vec<usize>,
}

impl Item {
    pub fn new(label: impl Into<String>, kind: CKind, detail: impl Into<String>, insert: impl Into<String>) -> Item {
        let label = label.into();
        Item { filter: label.clone(), label, kind, detail: detail.into(), insert: insert.into(), import: None, score: 0, matches: Vec::new() }
    }
}

/// Fuzzy match like VS Code: prefix and camelCase/subsequence matching.
pub fn fuzzy(pattern: &str, word: &str) -> Option<(i32, Vec<usize>)> {
    if pattern.is_empty() {
        return Some((0, Vec::new()));
    }
    let p: Vec<char> = pattern.chars().collect();
    let w: Vec<char> = word.chars().collect();
    if w.is_empty() || p.len() > w.len() {
        return None;
    }
    // first char must match a word start (first char or camel hump)
    if !w[0].eq_ignore_ascii_case(&p[0]) && !w.iter().enumerate().any(|(i, c)| c.eq_ignore_ascii_case(&p[0]) && (i == 0 || c.is_uppercase() || w[i - 1] == '_')) {
        return None;
    }
    let mut score = 0;
    let mut pos = Vec::new();
    let mut wi = 0;
    for (pi, pc) in p.iter().enumerate() {
        let mut found = None;
        while wi < w.len() {
            if w[wi].eq_ignore_ascii_case(pc) {
                found = Some(wi);
                break;
            }
            wi += 1;
        }
        let f = found?;
        if pi == 0 && f == 0 {
            score += 10;
        }
        if w[f] == *pc {
            score += 1;
        }
        if f > 0 && (w[f].is_uppercase() || w[f - 1] == '_') {
            score += 4;
        }
        if let Some(&last) = pos.last() {
            if f == last + 1 {
                score += 5;
            } else {
                score -= (f - last) as i32;
            }
        }
        pos.push(f);
        wi = f + 1;
    }
    if word.starts_with(pattern) {
        score += 30;
    } else if word.to_lowercase().starts_with(&pattern.to_lowercase()) {
        score += 20;
    }
    if word.len() == pattern.len() {
        score += 3;
    }
    Some((score, pos))
}

pub struct Context<'a> {
    pub text: &'a str,
    pub cursor: usize, // char index
    pub lang: &'static Lang,
    pub jdk: Option<&'a JavaIndex>,
    pub project: &'a [ClassInfo],
    pub explicit: bool,
}

pub struct Result {
    pub start: usize, // char index where the replaced prefix starts
    pub prefix: String,
    pub items: Vec<Item>,
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

pub fn complete(cx: &Context) -> Result {
    let chars: Vec<char> = cx.text.chars().collect();
    let cur = cx.cursor.min(chars.len());
    let mut st = cur;
    while st > 0 && is_ident(chars[st - 1]) {
        st -= 1;
    }
    let prefix: String = chars[st..cur].iter().collect();
    // java `Foo::bar` method references: no popup on its own
    if cx.lang.id == "java" && !cx.explicit && st >= 2 && chars[st - 1] == ':' && chars[st - 2] == ':' && st == cur {
        return Result { start: st, prefix, items: Vec::new() };
    }
    let mut items = if cx.lang.id == "java" {
        java_items(cx, &chars, st, &prefix)
    } else {
        generic_items(cx, &chars, st, cur)
    };
    // filter + score
    let mut seen = HashSet::new();
    items.retain_mut(|it| {
        if let Some((s, m)) = fuzzy(&prefix, &it.filter) {
            it.score = s * 10 - it.kind.rank() * 3 + it.score;
            it.matches = if it.filter == it.label { m } else { Vec::new() };
            seen.insert((it.label.clone(), it.detail.clone(), it.kind as u8))
        } else {
            false
        }
    });
    if prefix.is_empty() {
        // nothing typed yet: alphabetical like VS Code (locals/fields first)
        items.sort_by(|a, b| a.kind.rank().cmp(&b.kind.rank()).then(a.label.to_lowercase().cmp(&b.label.to_lowercase())));
    } else {
        items.sort_by(|a, b| b.score.cmp(&a.score).then(a.label.len().cmp(&b.label.len())).then(a.label.cmp(&b.label)));
    }
    items.truncate(300);
    // nothing useful: an exact single match of what was typed
    if items.len() == 1 && items[0].insert == prefix && !cx.explicit {
        items.clear();
    }
    Result { start: st, prefix, items }
}

// ------------------------------------------------------------------ generic

/// True when the completion at `start` follows a member access (`.`, `::`, `->`).
pub fn is_member_pos(chars: &[char], start: usize) -> bool {
    if start == 0 {
        return false;
    }
    let p = chars[start - 1];
    if p == '.' {
        // not a number like "3."
        return !(start >= 2 && chars[start - 2].is_ascii_digit() && !(start >= 3 && is_ident(chars[start - 3])));
    }
    start >= 2 && ((p == ':' && chars[start - 2] == ':') || (p == '>' && chars[start - 2] == '-'))
}

/// The qualifier before a member access: `std::chrono::|` → "std::chrono", `os.path.|` → "os.path",
/// `s.|` → "s", `foo().|` → "" (an expression).
fn qualifier(chars: &[char], start: usize) -> Option<String> {
    if !is_member_pos(chars, start) {
        return None;
    }
    let mut i = start;
    let mut parts: Vec<String> = Vec::new();
    let mut seps: Vec<&str> = Vec::new();
    loop {
        let sep = if i >= 1 && chars[i - 1] == '.' {
            "."
        } else if i >= 2 && chars[i - 1] == ':' && chars[i - 2] == ':' {
            "::"
        } else if i >= 2 && chars[i - 1] == '>' && chars[i - 2] == '-' {
            "->"
        } else {
            break;
        };
        i -= sep.len();
        let e = i;
        while i > 0 && is_ident(chars[i - 1]) {
            i -= 1;
        }
        let w: String = chars[i..e].iter().collect();
        if w.is_empty() || sep == "->" {
            // `foo().x` / `p->x`: a value, no module path
            if parts.is_empty() {
                return Some(String::new());
            }
            break;
        }
        parts.push(w);
        seps.push(sep);
    }
    parts.reverse();
    seps.reverse();
    let mut q = String::new();
    for (k, p) in parts.iter().enumerate() {
        if k > 0 {
            q.push_str(seps[k - 1]);
        }
        q.push_str(p);
    }
    Some(q)
}

fn generic_items(cx: &Context, chars: &[char], st: usize, cur: usize) -> Vec<Item> {
    let mut items = Vec::new();
    let qual = qualifier(chars, st);
    if let Some(q) = &qual {
        // member access: library members of a known module/namespace, else methods + words
        items.extend(crate::langapi::items(cx.lang.id, Some(q), cx.text));
    } else {
        for k in cx.lang.keywords.iter().chain(cx.lang.types.iter()) {
            items.push(Item::new(*k, CKind::Keyword, "keyword", *k));
        }
        for k in cx.lang.constants {
            items.push(Item::new(*k, CKind::Constant, "constant", *k));
        }
        for (label, body, desc) in snippets(cx.lang.id) {
            let mut it = Item::new(*label, CKind::Snippet, *desc, *body);
            it.score = -5;
            items.push(it);
        }
        items.extend(crate::langapi::items(cx.lang.id, None, cx.text));
    }
    let known: HashSet<String> = items.iter().map(|i| i.label.clone()).collect();
    // words of the document
    let mut seen = HashSet::new();
    let mut i = 0;
    while i < chars.len() {
        if is_ident(chars[i]) && !chars[i].is_ascii_digit() {
            let s = i;
            while i < chars.len() && is_ident(chars[i]) {
                i += 1;
            }
            if s == st && i == cur {
                continue;
            }
            if i - s >= 3 {
                let w: String = chars[s..i].iter().collect();
                if seen.insert(w.clone()) && !cx.lang.keywords.contains(&w.as_str()) && !known.contains(&w) {
                    items.push(Item::new(w.clone(), CKind::Text, "", w));
                }
            }
        } else {
            i += 1;
        }
    }
    items
}

pub fn snippets(lang: &str) -> &'static [(&'static str, &'static str, &'static str)] {
    match lang {
        "java" => &[
            ("sout", "System.out.println($0);", "System.out.println()"),
            ("souf", "System.out.printf(\"$0%n\");", "System.out.printf()"),
            ("serr", "System.err.println($0);", "System.err.println()"),
            ("main", "public static void main(String[] args) {\n\t$0\n}", "main method"),
            ("psvm", "public static void main(String[] args) {\n\t$0\n}", "main method"),
            ("fori", "for (int i = 0; i < $0; i++) {\n\t\n}", "indexed for loop"),
            ("foreach", "for (var item : $0) {\n\t\n}", "enhanced for loop"),
            ("iter", "for (var item : $0) {\n\t\n}", "enhanced for loop"),
            ("while", "while ($0) {\n\t\n}", "while loop"),
            ("dowhile", "do {\n\t$0\n} while ();", "do-while loop"),
            ("if", "if ($0) {\n\t\n}", "if statement"),
            ("ifelse", "if ($0) {\n\t\n} else {\n\t\n}", "if/else statement"),
            ("ifnull", "if ($0 == null) {\n\t\n}", "null check"),
            ("ifnn", "if ($0 != null) {\n\t\n}", "not-null check"),
            ("switch", "switch ($0) {\n\tcase  -> {\n\t}\n\tdefault -> {\n\t}\n}", "switch statement"),
            ("try", "try {\n\t$0\n} catch (Exception e) {\n\te.printStackTrace();\n}", "try/catch"),
            ("tryr", "try (var $0) {\n\t\n} catch (Exception e) {\n\te.printStackTrace();\n}", "try-with-resources"),
            ("ctor", "public ${CLASS}() {\n\t$0\n}", "constructor"),
            ("class", "public class ${FILE} {\n\t$0\n}", "class declaration"),
            ("interface", "public interface ${FILE} {\n\t$0\n}", "interface declaration"),
            ("enum", "public enum ${FILE} {\n\t$0\n}", "enum declaration"),
            ("record", "public record ${FILE}($0) {\n}", "record declaration"),
            ("method", "public void $0() {\n\t\n}", "method"),
            ("smethod", "public static void $0() {\n\t\n}", "static method"),
            ("field", "private $0;", "private field"),
            ("const", "public static final $0;", "constant"),
            ("toString", "@Override\npublic String toString() {\n\treturn $0;\n}", "toString()"),
            ("equals", "@Override\npublic boolean equals(Object o) {\n\tif (this == o) return true;\n\tif (!(o instanceof ${CLASS} other)) return false;\n\treturn $0;\n}", "equals()"),
            ("lambda", "($0) -> {\n\t\n}", "lambda"),
            ("scanner", "Scanner scanner = new Scanner(System.in);\n$0", "Scanner on System.in"),
            ("thread", "new Thread(() -> {\n\t$0\n}).start();", "start a thread"),
        ],
        "python" => &[
            ("def", "def $0():\n\tpass", "function"),
            ("class", "class $0:\n\tdef __init__(self):\n\t\tpass", "class"),
            ("main", "if __name__ == \"__main__\":\n\t$0", "main guard"),
            ("for", "for $0 in :\n\tpass", "for loop"),
            ("with", "with open($0) as f:\n\tpass", "with open"),
            ("try", "try:\n\t$0\nexcept Exception as e:\n\tprint(e)", "try/except"),
            ("print", "print($0)", "print"),
        ],
        "javascript" | "typescript" => &[
            ("log", "console.log($0);", "console.log"),
            ("function", "function $0() {\n\t\n}", "function"),
            ("arrow", "const $0 = () => {\n\t\n};", "arrow function"),
            ("for", "for (let i = 0; i < $0; i++) {\n\t\n}", "for loop"),
            ("forof", "for (const item of $0) {\n\t\n}", "for...of"),
            ("if", "if ($0) {\n\t\n}", "if"),
            ("try", "try {\n\t$0\n} catch (e) {\n\tconsole.error(e);\n}", "try/catch"),
            ("class", "class $0 {\n\tconstructor() {\n\t}\n}", "class"),
        ],
        "c" | "cpp" => &[
            ("main", "int main(int argc, char *argv[]) {\n\t$0\n\treturn 0;\n}", "main"),
            ("for", "for (int i = 0; i < $0; i++) {\n\t\n}", "for loop"),
            ("if", "if ($0) {\n\t\n}", "if"),
            ("printf", "printf(\"$0\\n\");", "printf"),
            ("include", "#include <$0>", "#include"),
        ],
        "rust" => &[
            ("fn", "fn $0() {\n\t\n}", "function"),
            ("main", "fn main() {\n\t$0\n}", "main"),
            ("println", "println!(\"$0\");", "println!"),
            ("struct", "struct $0 {\n\t\n}", "struct"),
            ("impl", "impl $0 {\n\t\n}", "impl block"),
            ("test", "#[test]\nfn $0() {\n\t\n}", "test function"),
        ],
        "html" => &[
            ("html5", "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n\t<meta charset=\"UTF-8\">\n\t<title>$0</title>\n</head>\n<body>\n\t\n</body>\n</html>", "HTML5 skeleton"),
            ("div", "<div>$0</div>", "div"),
            ("script", "<script>\n\t$0\n</script>", "script"),
        ],
        "markdown" => &[("code", "```$0\n\n```", "code block"), ("link", "[$0]()", "link"), ("table", "| $0 |  |\n|---|---|\n|  |  |", "table")],
        "powershell" => &[("function", "function $0 {\n\tparam()\n\t\n}", "function"), ("foreach", "foreach ($item in $0) {\n\t\n}", "foreach")],
        "shell" => &[("shebang", "#!/usr/bin/env bash\n$0", "shebang"), ("if", "if [ $0 ]; then\n\t\nfi", "if"), ("for", "for i in $0; do\n\t\ndone", "for")],
        _ => &[],
    }
}

// ------------------------------------------------------------------ Java

struct TypeRef<'a> {
    class: &'a ClassInfo,
    args: Vec<String>,
    is_static: bool,
    array: bool,
}

struct Resolver<'a> {
    jdk: Option<&'a JavaIndex>,
    project: &'a [ClassInfo],
    src: &'a SourceInfo,
}

impl<'a> Resolver<'a> {
    fn class(&self, name: &str) -> Option<&'a ClassInfo> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        // fully qualified?
        if name.contains('.') {
            if let Some(c) = self.project.iter().find(|c| c.fqn == name) {
                return Some(c);
            }
            if let Some(c) = self.jdk.and_then(|j| j.get(name)) {
                return Some(c);
            }
            let last = name.rsplit('.').next().unwrap_or(name);
            let cands: Vec<&ClassInfo> = self.project.iter().filter(|c| c.fqn.ends_with(&format!(".{name}")) || c.fqn == name).collect();
            if let Some(c) = cands.first() {
                return Some(c);
            }
            if let Some(j) = self.jdk {
                if let Some(c) = j.by_simple(last).into_iter().find(|c| c.fqn.ends_with(name)) {
                    return Some(c);
                }
            }
            return None;
        }
        // current file classes
        if let Some(c) = self.src.classes.iter().find(|c| c.simple == name) {
            return Some(c);
        }
        // explicit imports
        for imp in &self.src.imports {
            if imp.rsplit('.').next() == Some(name) {
                if let Some(c) = self.project.iter().find(|c| &c.fqn == imp) {
                    return Some(c);
                }
                if let Some(c) = self.jdk.and_then(|j| j.get(imp)) {
                    return Some(c);
                }
            }
        }
        // same package (project)
        if let Some(c) = self.project.iter().find(|c| c.simple == name && c.pkg == self.src.package) {
            return Some(c);
        }
        // wildcard imports
        for imp in &self.src.imports {
            if let Some(pkg) = imp.strip_suffix(".*") {
                let fq = format!("{pkg}.{name}");
                if let Some(c) = self.project.iter().find(|c| c.fqn == fq) {
                    return Some(c);
                }
                if let Some(c) = self.jdk.and_then(|j| j.get(&fq)) {
                    return Some(c);
                }
            }
        }
        if let Some(c) = self.jdk.and_then(|j| j.get(&format!("java.lang.{name}"))) {
            return Some(c);
        }
        if let Some(c) = self.project.iter().find(|c| c.simple == name) {
            return Some(c);
        }
        // any class with this simple name (prefer common packages)
        let j = self.jdk?;
        let mut c = j.by_simple(name);
        c.sort_by_key(|c| pkg_rank(&c.pkg));
        c.into_iter().next()
    }

    fn type_ref(&self, ty: &str, is_static: bool) -> Option<TypeRef<'a>> {
        let array = ty.trim_end().ends_with("[]") || ty.trim_end().ends_with("...");
        let raw = java::raw_type(ty);
        let class = self.class(&raw)?;
        Some(TypeRef { class, args: java::type_args(ty), is_static, array })
    }

    fn members(&self, t: &TypeRef<'a>) -> Vec<&'a java::Member> {
        match self.jdk {
            Some(j) => j.all_members(self.project, t.class),
            None => t.class.members.iter().collect(),
        }
    }

    /// Substitute class type params (E -> String) in a member type.
    fn subst(&self, t: &TypeRef, ty: &str) -> String {
        let mut out = ty.to_string();
        for (i, p) in t.class.type_params.iter().enumerate() {
            if let Some(a) = t.args.get(i) {
                out = replace_word(&out, p, a);
            }
        }
        out
    }
}

fn pkg_rank(pkg: &str) -> i32 {
    match pkg {
        "java.lang" => 0,
        "java.util" => 1,
        "java.io" => 2,
        "java.nio.file" => 3,
        "java.util.function" => 4,
        "java.time" => 5,
        "java.util.stream" => 6,
        "java.math" => 7,
        "java.net" => 8,
        _ if pkg.starts_with("java.util") => 9,
        _ if pkg.starts_with("java.awt") => 15,
        _ if pkg.starts_with("javax.swing") => 12,
        _ => 10,
    }
}

fn replace_word(s: &str, word: &str, with: &str) -> String {
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    let w: Vec<char> = word.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i..].starts_with(&w)
            && (i == 0 || !is_ident(cs[i - 1]))
            && (i + w.len() >= cs.len() || !is_ident(cs[i + w.len()]))
        {
            out.push_str(with);
            i += w.len();
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

#[derive(Debug)]
struct Seg {
    name: String,
    call: bool,
    literal: bool,
    new_obj: bool,
    index: bool,
}

/// Parse the expression before a '.' into segments: "a.b(x).c" -> [a, b(), c]
fn expr_segments(chars: &[char], dot: usize) -> Vec<Seg> {
    let mut segs = Vec::new();
    let mut i = dot; // position of '.'
    loop {
        let mut j = i;
        while j > 0 && chars[j - 1].is_whitespace() {
            j -= 1;
        }
        if j == 0 {
            break;
        }
        let mut call = false;
        let mut index = false;
        if chars[j - 1] == '"' {
            segs.push(Seg { name: "String".into(), call: false, literal: true, new_obj: false, index: false });
            break;
        }
        if chars[j - 1] == ']' {
            let mut d = 0;
            while j > 0 {
                j -= 1;
                match chars[j] {
                    ']' => d += 1,
                    '[' => {
                        d -= 1;
                        if d == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            index = true;
        }
        if j > 0 && chars[j - 1] == ')' {
            let mut d = 0;
            while j > 0 {
                j -= 1;
                match chars[j] {
                    ')' => d += 1,
                    '(' => {
                        d -= 1;
                        if d == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            call = true;
            while j > 0 && chars[j - 1].is_whitespace() {
                j -= 1;
            }
        }
        // generic args before call: foo.<T>bar() - rare, ignore
        let end = j;
        while j > 0 && is_ident(chars[j - 1]) {
            j -= 1;
        }
        if j == end {
            break;
        }
        let name: String = chars[j..end].iter().collect();
        // new Foo()
        let mut k = j;
        while k > 0 && chars[k - 1].is_whitespace() {
            k -= 1;
        }
        let new_obj = k >= 3 && chars[k - 3..k].iter().collect::<String>() == "new" && (k == 3 || !is_ident(chars[k - 4]));
        segs.push(Seg { name, call, literal: false, new_obj, index });
        if new_obj {
            break;
        }
        while k > 0 && chars[k - 1].is_whitespace() {
            k -= 1;
        }
        if k > 0 && chars[k - 1] == '.' {
            i = k - 1;
            continue;
        }
        break;
    }
    segs.reverse();
    segs
}

fn enclosing_class<'a>(src: &'a SourceInfo, cursor: usize) -> Option<&'a ClassInfo> {
    let mut best: Option<(&java::Symbol, usize)> = None;
    let mut class_i = 0;
    for s in src.symbols.iter() {
        if matches!(s.kind, "class" | "interface" | "enum") {
            if s.start <= cursor && cursor <= s.end {
                if best.map(|(b, _)| s.depth >= b.depth).unwrap_or(true) {
                    best = Some((s, class_i));
                }
            }
            class_i += 1;
        }
    }
    best.and_then(|(_, i)| src.classes.get(i)).or_else(|| src.classes.first())
}

fn member_items(r: &Resolver, t: &TypeRef, insert_parens: bool) -> Vec<Item> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    if t.array {
        items.push(Item::new("length", CKind::Field, "int", "length"));
        items.push(Item::new("clone()", CKind::Method, "", "clone()$0"));
        return items;
    }
    for m in r.members(t) {
        if t.is_static != m.is_static && !(t.is_static && false) {
            if t.is_static {
                continue;
            }
            // instance access to static members: allowed but rank lower
        }
        match m.kind {
            MemberKind::Method => {
                let ret = r.subst(t, &m.ret);
                let params = r.subst(t, &m.params);
                let label = format!("{}({})", m.name, params);
                if !seen.insert(label.clone()) {
                    continue;
                }
                let insert = if !insert_parens {
                    m.name.clone()
                } else if m.nparams == 0 {
                    format!("{}()$0", m.name)
                } else {
                    format!("{}($0)", m.name)
                };
                let mut it = Item::new(label, CKind::Method, ret, insert);
                it.filter = m.name.clone();
                if m.is_static != t.is_static {
                    it.score -= 20;
                }
                if matches!(m.name.as_str(), "wait" | "notify" | "notifyAll" | "getClass" | "hashCode") {
                    it.score -= 15;
                }
                items.push(it);
            }
            MemberKind::Field => {
                if !seen.insert(m.name.clone()) {
                    continue;
                }
                let kind = if m.is_static && m.name.chars().all(|c| c.is_uppercase() || c == '_' || c.is_ascii_digit()) { CKind::Constant } else { CKind::Field };
                items.push(Item::new(m.name.clone(), kind, r.subst(t, &m.ret), m.name.clone()));
            }
            MemberKind::Ctor => {}
        }
    }
    // overloaded methods (println() / println(String) ...): the caret goes between the
    // parentheses, because the shown entry is just one of several signatures
    let with_args: std::collections::HashSet<String> =
        items.iter().filter(|i| i.kind == CKind::Method && i.insert.ends_with("($0)")).map(|i| i.filter.clone()).collect();
    for it in items.iter_mut() {
        if it.kind == CKind::Method && it.insert.ends_with("()$0") && with_args.contains(&it.filter) {
            it.insert = format!("{}($0)", it.filter);
        }
    }
    if t.is_static {
        items.push(Item::new("class", CKind::Keyword, "Class<?>", "class"));
        // nested classes
        if let Some(j) = r.jdk {
            let prefix = format!("{}.", t.class.fqn);
            for c in j.classes.iter().filter(|c| c.fqn.starts_with(&prefix) && !c.fqn[prefix.len()..].contains('.')) {
                items.push(Item::new(c.simple.clone(), class_kind(c), c.fqn.clone(), c.simple.clone()));
            }
        }
    }
    items
}

fn class_kind(c: &ClassInfo) -> CKind {
    match c.kind.as_str() {
        "interface" | "annotation" => CKind::Interface,
        "enum" => CKind::Enum,
        _ => CKind::Class,
    }
}

fn java_items(cx: &Context, chars: &[char], st: usize, prefix: &str) -> Vec<Item> {
    let src = java::parse_source(cx.text);
    let r = Resolver { jdk: cx.jdk, project: cx.project, src: &src };
    let insert_parens = true;
    let mut items = Vec::new();

    // line text before the prefix
    let mut ls = st;
    while ls > 0 && chars[ls - 1] != '\n' {
        ls -= 1;
    }
    let line_before: String = chars[ls..st].iter().collect();
    let lt = line_before.trim_start();

    // import statements: package / class completion
    if lt.starts_with("import ") || lt.starts_with("package ") {
        let path = lt.trim_start_matches("import ").trim_start_matches("static ").trim_start_matches("package ").trim();
        let pkg = path.trim_end_matches('.');
        let mut seen = HashSet::new();
        if let Some(j) = cx.jdk {
            for p in j.packages.iter() {
                let rest = if pkg.is_empty() { Some(p.as_str()) } else { p.strip_prefix(&format!("{pkg}.")) };
                if let Some(rest) = rest {
                    let seg = rest.split('.').next().unwrap_or("");
                    if !seg.is_empty() && seen.insert(seg.to_string()) {
                        items.push(Item::new(seg, CKind::Module, "package", seg));
                    }
                }
            }
            if !pkg.is_empty() {
                for c in j.classes.iter().filter(|c| c.pkg == pkg && !c.fqn[pkg.len() + 1..].contains('.')) {
                    items.push(Item::new(c.simple.clone(), class_kind(c), c.fqn.clone(), format!("{};", c.simple)));
                }
                items.push(Item::new("*", CKind::Keyword, "all classes", "*;"));
            }
        }
        for c in cx.project {
            if c.pkg == pkg {
                items.push(Item::new(c.simple.clone(), class_kind(c), c.fqn.clone(), format!("{};", c.simple)));
            } else if let Some(rest) = if pkg.is_empty() { Some(c.pkg.as_str()) } else { c.pkg.strip_prefix(&format!("{pkg}.")) } {
                let seg = rest.split('.').next().unwrap_or("");
                if !seg.is_empty() && seen.insert(seg.to_string()) {
                    items.push(Item::new(seg, CKind::Module, "package", seg));
                }
            }
        }
        return items;
    }

    // member access
    if st > 0 && chars[st - 1] == '.' {
        let segs = expr_segments(chars, st - 1);
        if segs.is_empty() {
            return items;
        }
        let cursor = cx.cursor;
        let locals = java::locals_before(cx.text, cursor);
        let here = enclosing_class(&src, cursor);
        let mut cur: Option<TypeRef> = None;
        for (i, seg) in segs.iter().enumerate() {
            if i == 0 {
                cur = if seg.literal {
                    r.type_ref("String", false)
                } else if seg.new_obj {
                    r.type_ref(&seg.name, false)
                } else if seg.name == "this" {
                    here.map(|c| TypeRef { class: c, args: Vec::new(), is_static: false, array: false })
                } else if seg.name == "super" {
                    here.and_then(|c| c.supers.first()).and_then(|s| r.type_ref(s, false))
                } else if seg.call {
                    // unqualified method call in the current class
                    here.and_then(|c| {
                        let t = TypeRef { class: c, args: Vec::new(), is_static: false, array: false };
                        let ret = r.members(&t).into_iter().find(|m| m.name == seg.name && matches!(m.kind, MemberKind::Method)).map(|m| m.ret.clone());
                        ret.and_then(|ret| r.type_ref(&ret, false))
                    })
                } else if let Some((_, ty)) = locals.iter().rev().find(|(n, _)| *n == seg.name) {
                    r.type_ref(ty, false)
                } else if let Some(f) = here.and_then(|c| {
                    let t = TypeRef { class: c, args: Vec::new(), is_static: false, array: false };
                    r.members(&t).into_iter().find(|m| m.name == seg.name && matches!(m.kind, MemberKind::Field)).map(|m| m.ret.clone())
                }) {
                    r.type_ref(&f, false)
                } else if seg.name.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                    r.type_ref(&seg.name, true)
                } else {
                    None
                };
                if seg.index {
                    if let Some(t) = cur.as_mut() {
                        t.array = false;
                    }
                }
            } else {
                let Some(t) = cur.take() else { break };
                let members = r.members(&t);
                let m = if seg.call {
                    members.iter().find(|m| m.name == seg.name && matches!(m.kind, MemberKind::Method))
                } else {
                    members.iter().find(|m| m.name == seg.name && matches!(m.kind, MemberKind::Field))
                };
                cur = match m {
                    Some(m) => {
                        let ty = r.subst(&t, &m.ret);
                        r.type_ref(&ty, false)
                    }
                    None if !seg.call && t.is_static => {
                        // nested class: Map.Entry
                        r.type_ref(&format!("{}.{}", t.class.fqn, seg.name), true)
                    }
                    None => None,
                };
            }
            if cur.is_none() {
                break;
            }
        }
        if let Some(t) = cur {
            items = member_items(&r, &t, insert_parens);
        }
        return items;
    }

    let after_new = {
        let b: String = chars[ls..st].iter().collect();
        b.trim_end().ends_with("new")
    };
    let annotation = st > 0 && chars[st - 1] == '@';

    // classes
    let mut add_class = |c: &ClassInfo, items: &mut Vec<Item>| {
        let kind = class_kind(c);
        if annotation && c.kind != "annotation" {
            return;
        }
        let insert = if after_new {
            if c.type_params.is_empty() { format!("{}($0)", c.simple) } else { format!("{}<>($0)", c.simple) }
        } else {
            c.simple.clone()
        };
        let mut it = Item::new(c.simple.clone(), kind, c.pkg.clone(), insert);
        if !c.pkg.is_empty() && c.pkg != "java.lang" && c.pkg != src.package {
            it.import = Some(c.fqn.clone());
        }
        it.score -= pkg_rank(&c.pkg);
        if after_new {
            it.score += 30;
        }
        items.push(it);
    };
    for c in cx.project.iter() {
        add_class(c, &mut items);
    }
    for c in src.classes.iter() {
        if !cx.project.iter().any(|p| p.fqn == c.fqn) {
            add_class(c, &mut items);
        }
    }
    if let Some(j) = cx.jdk {
        if !prefix.is_empty() {
            let first = prefix.chars().next().unwrap().to_ascii_lowercase();
            for c in j.classes.iter() {
                if c.simple.chars().next().map(|x| x.to_ascii_lowercase()) == Some(first) && !c.fqn[c.pkg.len().min(c.fqn.len())..].trim_start_matches('.').contains('.') {
                    add_class(c, &mut items);
                }
            }
        }
    }
    if annotation {
        return items;
    }
    if after_new {
        return items;
    }

    // locals, fields, methods of the enclosing class
    for (name, ty) in java::locals_before(cx.text, cx.cursor) {
        let mut it = Item::new(name.clone(), CKind::Variable, ty, name);
        it.score += 15;
        items.push(it);
    }
    if let Some(here) = enclosing_class(&src, cx.cursor) {
        let t = TypeRef { class: here, args: Vec::new(), is_static: false, array: false };
        for mut it in member_items(&r, &t, insert_parens) {
            it.score += 5;
            items.push(it);
        }
    }
    for k in cx.lang.keywords.iter().chain(cx.lang.types.iter()) {
        items.push(Item::new(*k, CKind::Keyword, "", *k));
    }
    for k in cx.lang.constants {
        items.push(Item::new(*k, CKind::Keyword, "", *k));
    }
    let file_class = src.classes.first().map(|c| c.simple.clone()).unwrap_or_else(|| "Main".into());
    let here_name = enclosing_class(&src, cx.cursor).map(|c| c.simple.clone()).unwrap_or(file_class.clone());
    for (label, body, desc) in snippets("java") {
        let body = body.replace("${FILE}", &file_class).replace("${CLASS}", &here_name);
        let mut it = Item::new(*label, CKind::Snippet, *desc, body);
        it.score += 5;
        items.push(it);
    }
    items
}

/// Result of accepting an item: the new text and cursor (char index).
pub struct Applied {
    pub text: String,
    pub cursor: usize,
}

/// Apply a completion: replace [start, cursor) by the item's insert text (with indentation)
/// and add an import if needed.
pub fn apply(text: &str, start: usize, cursor: usize, item: &Item, indent_unit: &str, auto_import: bool) -> Applied {
    let chars: Vec<char> = text.chars().collect();
    // current line indentation
    let mut ls = start.min(chars.len());
    while ls > 0 && chars[ls - 1] != '\n' {
        ls -= 1;
    }
    let indent: String = chars[ls..].iter().take_while(|c| **c == ' ' || **c == '\t').collect();
    // consume identifier chars after the cursor (like VS Code's "replace" mode for the word)
    let mut end = cursor.min(chars.len());
    while end < chars.len() && is_ident(chars[end]) {
        end += 1;
    }
    let mut ins = item.insert.replace('\t', indent_unit).replace('\n', &format!("\n{indent}"));
    // don't double "(" if one follows already
    if end < chars.len() && chars[end] == '(' && ins.contains('(') {
        if let Some(p) = ins.find('(') {
            ins.truncate(p);
            ins.push_str("$0");
        }
    }
    let marker = ins.find("$0");
    let ins_clean = ins.replace("$0", "");
    let before: String = chars[..start].iter().collect();
    let after: String = chars[end..].iter().collect();
    let cursor_in_ins = marker.map(|m| ins[..m].chars().count()).unwrap_or(ins_clean.chars().count());
    let mut new_text = format!("{before}{ins_clean}{after}");
    let mut new_cursor = start + cursor_in_ins;
    if auto_import {
        if let Some(imp) = &item.import {
            if let Some((pos, line)) = import_position(&new_text, imp) {
                let line_chars = line.chars().count();
                let byte = new_text.char_indices().nth(pos).map(|(b, _)| b).unwrap_or(new_text.len());
                new_text.insert_str(byte, &line);
                if pos <= new_cursor {
                    new_cursor += line_chars;
                }
            }
        }
    }
    Applied { text: new_text, cursor: new_cursor }
}

/// `#include <x>` / `import x` / `use x;` ...: where to put a raw import line, or None if present.
fn raw_import_position(text: &str, line: &str) -> Option<(usize, String)> {
    let key = line.split_whitespace().next().unwrap_or("");
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // already there?
    let norm = |s: &str| s.trim().trim_end_matches(';').replace('"', "<").replace('\'', "<").replace('>', "<");
    let want = norm(line);
    let what = line[key.len()..].trim().trim_end_matches(';').trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>');
    let last_seg = what.rsplit("::").next().unwrap_or(what);
    let mut in_block = false;
    for l in &lines {
        let t = l.trim();
        if norm(t) == want || t.starts_with(&format!("{} ", line.trim_end_matches(';'))) || t.starts_with(&format!("{},", line)) {
            return None;
        }
        if key == "import" && t == "import (" {
            in_block = true;
        } else if in_block && t == ")" {
            in_block = false;
        } else if in_block && t.trim_matches('"') == what {
            return None;
        }
        // rust: `use std::collections::{HashMap, HashSet};`
        if key == "use" && t.starts_with("use ") && t.contains('{') && t.contains(last_seg) {
            return None;
        }
    }
    // after the last line of the same kind
    let mut pos = 0usize;
    let mut after: Option<usize> = None;
    let mut package_end: Option<usize> = None;
    let mut lead_end = 0usize;
    let mut leading = true;
    let mut block_open: Option<usize> = None;
    for l in &lines {
        let t = l.trim();
        let n = l.chars().count();
        if key == "import" && t == "import (" {
            block_open = Some(pos + n);
        }
        if t.starts_with(&format!("{key} ")) || (key == "import" && t.starts_with("from ") && t.contains(" import ")) {
            after = Some(pos + n);
        } else if t.starts_with("package ") {
            package_end = Some(pos + n);
        }
        if leading && (t.starts_with("#!") || t.starts_with("# -*-") || t.starts_with("//") || (t.starts_with('#') && key != "#include" && !t.starts_with("#include"))) {
            lead_end = pos + n;
        } else if !t.is_empty() {
            leading = false;
        }
        pos += n;
    }
    if let Some(b) = block_open {
        // go: import ( ... ) block
        return Some((b, format!("\t\"{what}\"\n")));
    }
    if let Some(a) = after {
        return Some((a, format!("{line}\n")));
    }
    if let Some(p) = package_end {
        return Some((p, format!("\n{line}\n")));
    }
    Some((lead_end, format!("{line}\n\n")))
}

/// Where to insert "import x;" (char index) and the line to insert, or None if already imported.
pub fn import_position(text: &str, fqn: &str) -> Option<(usize, String)> {
    if fqn.contains(' ') || fqn.starts_with('#') {
        return raw_import_position(text, fqn);
    }
    let pkg = fqn.rsplit_once('.').map(|(p, _)| p).unwrap_or("");
    let src = java::parse_source(text);
    if src.package == pkg {
        return None;
    }
    for imp in &src.imports {
        if imp == fqn || imp.strip_suffix(".*") == Some(pkg) {
            return None;
        }
    }
    // after the last import, else after package, else top
    let mut last_import_end = None;
    let mut package_end = None;
    let mut pos = 0usize;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        let n = line.chars().count();
        if t.starts_with("import ") {
            last_import_end = Some(pos + n);
        } else if t.starts_with("package ") {
            package_end = Some(pos + n);
        }
        pos += n;
        if t.starts_with("public ") || t.starts_with("class ") || t.starts_with("final ") || t.starts_with("abstract ") {
            break;
        }
    }
    let nl = if text.ends_with('\n') || text.contains('\n') { "\n" } else { "\n" };
    match (last_import_end, package_end) {
        (Some(e), _) => Some((e, format!("import {fqn};{nl}"))),
        (None, Some(e)) => Some((e, format!("{nl}import {fqn};{nl}"))),
        _ => Some((0, format!("import {fqn};{nl}{nl}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lang: &str, text: &str) -> Result {
        let cursor = text.find('|').unwrap();
        let t = text.replace('|', "");
        let cursor = t[..cursor].chars().count();
        let cx = Context { text: &t, cursor, lang: crate::highlight::by_id(lang), jdk: None, project: &[], explicit: false };
        complete(&cx)
    }

    fn accept(lang: &str, text: &str, label: &str) -> String {
        let r = run(lang, text);
        let it = r.items.iter().find(|i| i.label == label).unwrap_or_else(|| panic!("{label} not offered"));
        let t = text.replace('|', "");
        let cursor = text.find('|').unwrap();
        apply(&t, r.start, cursor, it, "    ", true).text
    }

    #[test]
    fn c_printf_adds_include() {
        let out = accept("c", "int main(void) {
    prin|
}
", "printf");
        assert!(out.starts_with("#include <stdio.h>

int main"), "{out}");
        assert!(out.contains("printf()"));
        // already included: nothing added
        let out = accept("c", "#include <stdio.h>
int main(void) {
    prin|
}
", "printf");
        assert_eq!(out.matches("#include").count(), 1);
        // a second header goes after the first
        let out = accept("c", "#include <stdio.h>

int main(void) {
    mall|
}
", "malloc");
        assert!(out.starts_with("#include <stdio.h>
#include <stdlib.h>
"), "{out}");
    }

    #[test]
    fn cpp_std_members() {
        let r = run("cpp", "int main() {
    std::vec|
}");
        assert!(r.items.iter().any(|i| i.label == "vector"));
        let out = accept("cpp", "#include <iostream>
int main() {
    std::vec|
}", "vector");
        assert!(out.contains("#include <iostream>
#include <vector>
"), "{out}");
        assert!(out.contains("std::vector<>"));
        // top level without `using namespace std` inserts the std:: prefix
        let out = accept("cpp", "int main() {
    cou|
}", "cout");
        assert!(out.contains("std::cout"), "{out}");
        let r = run("cpp", "int main() {
    v.push|
}");
        assert!(r.items.iter().any(|i| i.label == "push_back"));
    }

    #[test]
    fn python_modules() {
        let out = accept("python", "def main():
    x = math.sq|
", "sqrt");
        assert!(out.starts_with("import math

def main"), "{out}");
        let out = accept("python", "import os

x = math.sq|
", "sqrt");
        assert!(out.starts_with("import os
import math
"), "{out}");
        let r = run("python", "xs = []
xs.app|");
        assert!(r.items.iter().any(|i| i.label == "append"));
        let r = run("python", "p = os.path.jo|");
        assert!(r.items.iter().any(|i| i.label == "join"));
    }

    #[test]
    fn go_and_rust() {
        let out = accept("go", "package main

import (
	\"os\"
)

func main() {
	fmt.Prin|
}
", "Println");
        assert!(out.contains("import (
	\"fmt\"
	\"os\"
)"), "{out}");
        let out = accept("rust", "fn main() {
    let m = HashM|
}
", "HashMap");
        assert!(out.starts_with("use std::collections::HashMap;

fn main"), "{out}");
        let r = run("rust", "fn main() {
    std::fs::re|
}");
        assert!(r.items.iter().any(|i| i.label == "read_to_string"));
    }
}
