//! Text document model + text operations (char-index based).

use crate::highlight::{self, Lang};
use crate::java::Diag;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct Find {
    pub open: bool,
    pub replace_open: bool,
    pub query: String,
    pub replace: String,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub matches: Vec<(usize, usize)>,
    pub current: usize,
    pub key: u64,
    pub focus_query: bool,
    pub error: bool,
}

impl Default for Find {
    fn default() -> Self {
        Find { open: false, replace_open: false, query: String::new(), replace: String::new(), case: false, word: false, regex: false, matches: Vec::new(), current: 0, key: 0, focus_query: false, error: false }
    }
}

pub struct CompState {
    pub items: Vec<crate::completion::Item>,
    pub selected: usize,
    pub start: usize,
    pub scroll: usize,
    pub visible_from: f64,
}

pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub untitled: String,
    pub text: String,
    saved_hash: u64,
    pub dirty: bool,
    pub rev: u64,
    pub lang: &'static Lang,
    pub crlf: bool,
    pub mtime: Option<SystemTime>,
    /// (primary, secondary) char indices of the selection (last frame)
    pub sel: (usize, usize),
    pub pending_sel: Option<(usize, usize)>,
    pub reveal: Option<bool>, // Some(center)
    pub focus: bool,
    pub find: Find,
    pub diags: Vec<Diag>,
    pub completion: Option<CompState>,
    pub last_edit: f64,
    pub check_rev: u64,
    pub preview: bool,
    pub message: Option<String>,
    /// Binary / too large: shown as a message only, never edited or written back
    /// (writing the empty text would destroy the file).
    pub read_only: bool,
    pub scroll_to: Option<f32>,
    pub scroll_y: f32,
    pub view_h: f32,
    pub content_h: f32,
    pub line_h: f32,
    pub lines_cache: (u64, Vec<usize>, Vec<u32>), // rev, line starts (byte), indent widths
    pub outline: Option<(u64, crate::java::SourceInfo)>,
    pub hl: HlCache,
    pub galley_cache: Option<(u64, std::sync::Arc<egui::Galley>)>,
    pub autosave_due: Option<f64>,
    /// undo history: the text before each change group (oldest first) and what undo took back
    pub undo: Vec<String>,
    pub redo: Vec<String>,
    /// the text as of the last recorded change
    shadow: String,
    /// time of the last recorded change (typing within a second is one undo step)
    undo_t: f64,
}

/// Undo steps kept per document.
const UNDO_MAX: usize = 300;

#[derive(Default)]
pub struct HlCache {
    pub key: u64,
    pub spans: std::sync::Arc<Vec<highlight::Span>>,
}

pub fn hash_str(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

impl Document {
    pub fn new_untitled(id: u64, n: usize) -> Document {
        Document::with_text(id, None, format!("Untitled-{n}"), String::new(), highlight::plain(), false)
    }

    fn with_text(id: u64, path: Option<PathBuf>, untitled: String, text: String, lang: &'static Lang, crlf: bool) -> Document {
        let h = hash_str(&text);
        let text_copy = text.clone();
        Document {
            id,
            path,
            untitled,
            text,
            saved_hash: h,
            dirty: false,
            rev: 1,
            lang,
            crlf,
            mtime: None,
            sel: (0, 0),
            pending_sel: None,
            reveal: None,
            focus: true,
            find: Find::default(),
            diags: Vec::new(),
            completion: None,
            last_edit: 0.0,
            check_rev: 0,
            preview: false,
            message: None,
            read_only: false,
            scroll_to: None,
            scroll_y: 0.0,
            view_h: 0.0,
            content_h: 0.0,
            line_h: 18.0,
            lines_cache: (0, Vec::new(), Vec::new()),
            outline: None,
            hl: HlCache::default(),
            galley_cache: None,
            autosave_due: None,
            undo: Vec::new(),
            redo: Vec::new(),
            shadow: text_copy,
            undo_t: f64::NEG_INFINITY,
        }
    }

    pub fn open(id: u64, path: &Path) -> Result<Document, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let lang = highlight::detect(path);
        let binary = bytes.iter().take(8000).any(|b| *b == 0);
        if binary || bytes.len() > 30_000_000 {
            let mut d = Document::with_text(id, Some(path.to_path_buf()), String::new(), String::new(), lang, false);
            d.message = Some(if binary {
                "The file is not displayed in the text editor because it is either binary or uses an unsupported text encoding.".into()
            } else {
                "The file is too large to be opened (> 30 MB).".into()
            });
            d.read_only = true;
            return Ok(d);
        }
        let mut text = match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(e) => e.into_bytes().iter().map(|&b| b as char).collect(), // Latin-1 fallback
        };
        if text.starts_with('\u{feff}') {
            text.remove(0);
        }
        let crlf = text.contains("\r\n");
        if crlf {
            text = text.replace("\r\n", "\n");
        }
        let mut d = Document::with_text(id, Some(path.to_path_buf()), String::new(), text, lang, crlf);
        d.mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        Ok(d)
    }

    pub fn title(&self) -> String {
        match &self.path {
            Some(p) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            None => self.untitled.clone(),
        }
    }

    pub fn mark_changed(&mut self, now: f64) {
        self.record_undo(now);
        self.rev += 1;
        self.dirty = hash_str(&self.text) != self.saved_hash;
        self.last_edit = now;
    }

    pub fn save(&mut self, trim: bool, final_newline: bool) -> Result<(), String> {
        let Some(path) = self.path.clone() else { return Err("no path".into()) };
        if self.read_only {
            self.dirty = false;
            return Err(format!("{} is a binary (or very large) file - KavIDE does not save it.", self.title()));
        }
        if trim {
            let t: Vec<&str> = self.text.split('\n').map(|l| l.trim_end_matches([' ', '\t'])).collect();
            let nt = t.join("\n");
            if nt != self.text {
                self.text = nt;
                self.rev += 1;
            }
        }
        if final_newline && !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
            self.rev += 1;
        }
        let out = if self.crlf { self.text.replace('\n', "\r\n") } else { self.text.clone() };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&path, out).map_err(|e| format!("Failed to save '{}': {e}", path.display()))?;
        self.saved_hash = hash_str(&self.text);
        self.dirty = false;
        self.mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        Ok(())
    }

    /// Reload from disk (external change).
    pub fn reload(&mut self) -> bool {
        let Some(p) = self.path.clone() else { return false };
        if let Ok(d) = Document::open(self.id, &p) {
            self.text = d.text;
            // reloading can be undone too (like VS Code)
            self.record_undo(f64::NEG_INFINITY);
            self.crlf = d.crlf;
            self.saved_hash = hash_str(&self.text);
            self.dirty = false;
            self.mtime = d.mtime;
            self.rev += 1;
            let n = self.text.chars().count();
            self.pending_sel = Some((self.sel.0.min(n), self.sel.0.min(n)));
            return true;
        }
        false
    }

    /// Remember the text before a change for undo. Small changes (typing) within a second
    /// form one undo step (a new line starts a new one); anything bigger (paste, commands) is its own step.
    fn record_undo(&mut self, now: f64) {
        if self.text == self.shadow {
            return;
        }
        let small = self.text.len().abs_diff(self.shadow.len()) <= 4;
        let merge = small && now - self.undo_t < 1.0 && !self.undo.is_empty() && self.text.bytes().filter(|b| *b == b'\n').count() == self.shadow.bytes().filter(|b| *b == b'\n').count();
        if !merge {
            let prev = std::mem::take(&mut self.shadow);
            self.undo.push(prev);
            if self.undo.len() > UNDO_MAX {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.shadow = self.text.clone();
        self.undo_t = now;
    }

    /// Undo (or redo) the last change. Returns false when there is nothing to undo.
    pub fn undo(&mut self, redo: bool) -> bool {
        // a change that was not recorded yet (e.g. trimmed on save) counts first
        self.record_undo(f64::NEG_INFINITY);
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(t) = from.pop() else { return false };
        to.push(std::mem::replace(&mut self.text, t));
        self.shadow = self.text.clone();
        self.undo_t = f64::NEG_INFINITY;
        // cursor: end of the changed part
        let other = to.last().map(String::as_str).unwrap_or("");
        let a: Vec<char> = self.text.chars().collect();
        let b: Vec<char> = other.chars().collect();
        let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
        let c = a.len() - suf;
        self.rev += 1;
        self.dirty = hash_str(&self.text) != self.saved_hash;
        self.completion = None;
        self.pending_sel = Some((c, c));
        self.reveal = Some(false);
        self.focus = true;
        true
    }

    pub fn set_path(&mut self, p: PathBuf) {
        self.lang = highlight::detect(&p);
        self.path = Some(p);
        self.rev += 1;
    }

    pub fn line_starts(&mut self) -> &Vec<usize> {
        self.ensure_lines(4);
        &self.lines_cache.1
    }

    pub fn ensure_lines(&mut self, tab: usize) {
        if self.lines_cache.0 == self.rev {
            return;
        }
        let mut starts = vec![0usize];
        for (i, b) in self.text.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i + 1);
            }
        }
        // indentation width per line (blank lines inherit min of neighbours)
        let n = starts.len();
        let bytes = self.text.as_bytes();
        let mut ind: Vec<i64> = Vec::with_capacity(n);
        for (li, &s) in starts.iter().enumerate() {
            let e = if li + 1 < n { starts[li + 1] - 1 } else { bytes.len() };
            let mut w = 0i64;
            let mut blank = true;
            for &b in &bytes[s..e] {
                match b {
                    b' ' => w += 1,
                    b'\t' => w += tab as i64 - (w % tab as i64),
                    b'\r' => {}
                    _ => {
                        blank = false;
                        break;
                    }
                }
            }
            ind.push(if blank { -1 } else { w });
        }
        let mut res = vec![0u32; n];
        let mut prev = 0i64;
        for i in 0..n {
            if ind[i] >= 0 {
                prev = ind[i];
                res[i] = ind[i] as u32;
            } else {
                let next = ind[i..].iter().find(|v| **v >= 0).copied().unwrap_or(0);
                res[i] = prev.min(next) as u32;
            }
        }
        self.lines_cache = (self.rev, starts, res);
    }

    /// 0-based line and column (chars) of a char index.
    pub fn line_col(&self, ci: usize) -> (usize, usize) {
        let mut line = 0;
        let mut col = 0;
        for (i, c) in self.text.chars().enumerate() {
            if i >= ci {
                break;
            }
            if c == '\n' {
                line += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        (line, col)
    }

    /// char index of (line, col), both 0-based.
    pub fn char_of_line_col(&self, line: usize, col: usize) -> usize {
        let mut l = 0;
        let mut i = 0;
        let mut it = self.text.chars().peekable();
        while l < line {
            match it.next() {
                Some('\n') => {
                    l += 1;
                    i += 1;
                }
                Some(_) => i += 1,
                None => return i,
            }
        }
        let mut c = 0;
        while c < col {
            match it.next() {
                Some('\n') | None => break,
                Some(_) => {
                    i += 1;
                    c += 1;
                }
            }
        }
        i
    }

    pub fn select(&mut self, a: usize, b: usize, center: bool) {
        self.pending_sel = Some((a, b));
        self.reveal = Some(center);
        self.focus = true;
    }

    pub fn goto_line(&mut self, line: usize, col: usize) {
        let i = self.char_of_line_col(line, col);
        self.select(i, i, true);
    }

    pub fn eol_label(&self) -> &'static str {
        if self.crlf { "CRLF" } else { "LF" }
    }
}

// ------------------------------------------------------------------ text ops

pub struct Edit {
    pub text: String,
    pub sel: (usize, usize),
}

fn line_start(cs: &[char], i: usize) -> usize {
    let mut s = i.min(cs.len());
    while s > 0 && cs[s - 1] != '\n' {
        s -= 1;
    }
    s
}

fn line_end(cs: &[char], i: usize) -> usize {
    let mut e = i.min(cs.len());
    while e < cs.len() && cs[e] != '\n' {
        e += 1;
    }
    e
}

/// Lines touched by the selection: (first line start, last line end (excl. \n))
fn sel_lines(cs: &[char], a: usize, b: usize) -> (usize, usize) {
    let (s, mut e) = (a.min(b), a.max(b));
    if e > s && e > 0 && cs.get(e - 1) == Some(&'\n') {
        e -= 1;
    }
    (line_start(cs, s), line_end(cs, e))
}

fn collect(cs: &[char]) -> String {
    cs.iter().collect()
}

pub fn indent_unit(tab_size: usize, spaces: bool) -> String {
    if spaces { " ".repeat(tab_size) } else { "\t".into() }
}

/// Replace selection with text.
pub fn insert(text: &str, sel: (usize, usize), ins: &str) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let (s, e) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let mut out: Vec<char> = Vec::with_capacity(cs.len() + ins.len());
    out.extend_from_slice(&cs[..s]);
    out.extend(ins.chars());
    out.extend_from_slice(&cs[e..]);
    let c = s + ins.chars().count();
    Edit { text: collect(&out), sel: (c, c) }
}

const PAIRS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\''), ('`', '`')];

/// Typing a char with auto-closing. Returns None if default behaviour is fine.
pub fn type_char(text: &str, sel: (usize, usize), c: char, lang: &Lang) -> Option<Edit> {
    let cs: Vec<char> = text.chars().collect();
    let (s, e) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let next = cs.get(e).copied();
    let prev = if s > 0 { cs.get(s - 1).copied() } else { None };
    // overtype closing char
    if s == e && Some(c) == next && matches!(c, ')' | ']' | '}' | '"' | '\'' | '`') {
        return Some(Edit { text: text.to_string(), sel: (s + 1, s + 1) });
    }
    let close = PAIRS.iter().find(|(o, _)| *o == c).map(|(_, cl)| *cl)?;
    let is_quote = c == '"' || c == '\'' || c == '`';
    if c == '`' && !matches!(lang.id, "javascript" | "typescript" | "markdown" | "go") {
        return None;
    }
    if c == '\'' && matches!(lang.id, "markdown" | "plaintext" | "rust") {
        return None;
    }
    if s != e {
        // wrap selection
        let inner: String = cs[s..e].iter().collect();
        let mut out: Vec<char> = cs[..s].to_vec();
        out.push(c);
        out.extend(inner.chars());
        out.push(close);
        out.extend_from_slice(&cs[e..]);
        return Some(Edit { text: collect(&out), sel: (s + 1, e + 1) });
    }
    if is_quote {
        if prev.map(|p| p.is_alphanumeric() || p == '\\' || p == c).unwrap_or(false) {
            return None;
        }
    }
    if next.map(|n| n.is_alphanumeric() || n == '_').unwrap_or(false) {
        return None;
    }
    let mut out: Vec<char> = cs[..s].to_vec();
    out.push(c);
    out.push(close);
    out.extend_from_slice(&cs[e..]);
    Some(Edit { text: collect(&out), sel: (s + 1, s + 1) })
}

/// Backspace between an auto-closed pair deletes both.
pub fn backspace_pair(text: &str, sel: (usize, usize)) -> Option<Edit> {
    if sel.0 != sel.1 || sel.0 == 0 {
        return None;
    }
    let cs: Vec<char> = text.chars().collect();
    let i = sel.0.min(cs.len());
    let (p, n) = (cs.get(i - 1).copied()?, cs.get(i).copied()?);
    if PAIRS.iter().any(|(o, c)| *o == p && *c == n) {
        let mut out = cs[..i - 1].to_vec();
        out.extend_from_slice(&cs[i + 1..]);
        return Some(Edit { text: collect(&out), sel: (i - 1, i - 1) });
    }
    None
}

/// Backspace over spaces deletes back to the previous tab stop, so spaces
/// inserted by Tab behave like one tab (VS Code "useTabStops").
pub fn backspace_indent(text: &str, sel: (usize, usize), tab_size: usize) -> Option<Edit> {
    if sel.0 != sel.1 || sel.0 == 0 || tab_size < 2 {
        return None;
    }
    let cs: Vec<char> = text.chars().collect();
    let i = sel.0.min(cs.len());
    let ls = line_start(&cs, i);
    let col = i - ls;
    if col == 0 || cs[i - 1] != ' ' {
        return None;
    }
    let target = ls + (col - 1) / tab_size * tab_size;
    let mut st = i;
    while st > target && cs[st - 1] == ' ' {
        st -= 1;
    }
    if i - st < 2 {
        return None;
    }
    let mut out = cs[..st].to_vec();
    out.extend_from_slice(&cs[i..]);
    Some(Edit { text: collect(&out), sel: (st, st) })
}

pub fn enter(text: &str, sel: (usize, usize), unit: &str, lang: &Lang) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let (s, e) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let ls = line_start(&cs, s);
    let indent: String = cs[ls..s].iter().take_while(|c| **c == ' ' || **c == '\t').collect();
    let before: String = cs[ls..s].iter().collect();
    let bt = before.trim_end();
    let prev = bt.chars().last();
    let next = cs.get(e).copied();
    let opens = matches!(prev, Some('{') | Some('(') | Some('['))
        || (prev == Some(':') && matches!(lang.id, "python" | "yaml"))
        || (prev == Some('>') && lang.mode == highlight::Mode::Markup && !bt.ends_with("/>") && !bt.trim_start().starts_with("</") && !bt.ends_with("-->"));
    let mut ins = String::from("\n");
    ins.push_str(&indent);
    let mut cursor_extra = 0;
    // inside a javadoc / block comment: continue " * "
    let tl = bt.trim_start();
    if (tl.starts_with("/**") || tl.starts_with("* ") || tl == "*" || tl.starts_with("/*")) && !tl.ends_with("*/") && lang.block_comment.map(|b| b.0 == "/*").unwrap_or(false) {
        let star = if tl.starts_with("/*") { " * " } else { "* " };
        ins.push_str(star);
        let mut out: Vec<char> = cs[..s].to_vec();
        out.extend(ins.chars());
        let c = out.len();
        // close javadoc automatically
        let rest: String = cs[e..].iter().collect();
        if tl.starts_with("/**") && !rest.contains("*/") {
            out.extend(format!("\n{indent} */").chars());
        }
        out.extend_from_slice(&cs[e..]);
        return Edit { text: collect(&out), sel: (c, c) };
    }
    if opens {
        ins.push_str(unit);
        let closes = matches!((prev, next), (Some('{'), Some('}')) | (Some('('), Some(')')) | (Some('['), Some(']')))
            || (lang.mode == highlight::Mode::Markup && prev == Some('>') && next == Some('<'));
        if closes {
            cursor_extra = ins.chars().count();
            ins.push('\n');
            ins.push_str(&indent);
        }
    }
    let mut out: Vec<char> = cs[..s].to_vec();
    // remove trailing whitespace of the current line part
    while out.len() > ls && matches!(out.last(), Some(' ') | Some('\t')) && !out[ls..].iter().all(|c| *c == ' ' || *c == '\t') {
        out.pop();
    }
    let base = out.len();
    out.extend(ins.chars());
    let c = if cursor_extra > 0 { base + cursor_extra } else { out.len() };
    out.extend_from_slice(&cs[e..]);
    Edit { text: collect(&out), sel: (c, c) }
}

/// Tab / Shift+Tab: indent selection or insert indentation.
pub fn tab(text: &str, sel: (usize, usize), unit: &str, tab_size: usize, outdent: bool) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let multi = cs[a..b].contains(&'\n');
    if !multi && !outdent {
        // insert spaces to the next tab stop
        let ls = line_start(&cs, a);
        let col = a - ls;
        let ins = if unit == "\t" { "\t".to_string() } else { " ".repeat(tab_size - col % tab_size) };
        return insert(text, (a, b), &ins);
    }
    indent_lines(text, sel, unit, tab_size, outdent)
}

pub fn indent_lines(text: &str, sel: (usize, usize), unit: &str, tab_size: usize, outdent: bool) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let (ls, le) = sel_lines(&cs, a, b);
    let block: String = cs[ls..le].iter().collect();
    let mut new_a = a;
    let mut new_b = b;
    let mut out_lines = Vec::new();
    let mut first = true;
    for line in block.split('\n') {
        let (nl, delta) = if outdent {
            let mut removed = 0;
            let mut chars = line.chars();
            let mut rest = line;
            if line.starts_with('\t') {
                removed = 1;
                rest = &line[1..];
            } else {
                while removed < tab_size && chars.next() == Some(' ') {
                    removed += 1;
                }
                rest = &rest[removed..];
            }
            (rest.to_string(), -(removed as i64))
        } else if line.trim().is_empty() && block.contains('\n') {
            (line.to_string(), 0)
        } else {
            (format!("{unit}{line}"), unit.chars().count() as i64)
        };
        if first {
            new_a = (new_a as i64 + delta).max(ls as i64) as usize;
            first = false;
        }
        new_b = (new_b as i64 + delta).max(ls as i64) as usize;
        out_lines.push(nl);
    }
    let mut out: Vec<char> = cs[..ls].to_vec();
    out.extend(out_lines.join("\n").chars());
    out.extend_from_slice(&cs[le..]);
    let sel = if sel.0 <= sel.1 { (new_a, new_b) } else { (new_b, new_a) };
    if a == b {
        return Edit { text: collect(&out), sel: (new_a, new_a) };
    }
    Edit { text: collect(&out), sel }
}

pub fn toggle_comment(text: &str, sel: (usize, usize), lang: &Lang) -> Option<Edit> {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let (ls, le) = sel_lines(&cs, a, b);
    let block: String = cs[ls..le].iter().collect();
    let lines: Vec<&str> = block.split('\n').collect();
    let Some(lc) = lang.line_comments.first().map(|s| s.trim_end()) else {
        // block comment only (HTML, CSS)
        let (o, c) = lang.block_comment?;
        let t = block.trim();
        let new = if t.starts_with(o) && t.ends_with(c) {
            block.replacen(&format!("{o} "), "", 1).replacen(o, "", 1).replacen(&format!(" {c}"), "", 1).replacen(c, "", 1)
        } else {
            let ind: String = block.chars().take_while(|c| c.is_whitespace()).collect();
            format!("{ind}{o} {} {c}", block.trim_start())
        };
        let mut out: Vec<char> = cs[..ls].to_vec();
        out.extend(new.chars());
        out.extend_from_slice(&cs[le..]);
        let delta = new.chars().count() as i64 - block.chars().count() as i64;
        return Some(Edit { text: collect(&out), sel: (a, (b as i64 + delta).max(0) as usize) });
    };
    let non_empty: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
    if non_empty.is_empty() {
        return None;
    }
    let all_commented = non_empty.iter().all(|l| l.trim_start().starts_with(lc));
    let min_ind = non_empty.iter().map(|l| l.chars().take_while(|c| *c == ' ' || *c == '\t').count()).min().unwrap_or(0);
    let mut first_delta = 0i64;
    let mut total = 0i64;
    let new_lines: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let (nl, d) = if l.trim().is_empty() {
                (l.to_string(), 0)
            } else if all_commented {
                let p = l.find(lc).unwrap();
                let mut rest = &l[p + lc.len()..];
                let mut d = -(lc.chars().count() as i64);
                if rest.starts_with(' ') {
                    rest = &rest[1..];
                    d -= 1;
                }
                (format!("{}{}", &l[..p], rest), d)
            } else {
                let pre: String = l.chars().take(min_ind).collect();
                let post: String = l.chars().skip(min_ind).collect();
                (format!("{pre}{lc} {post}"), lc.chars().count() as i64 + 1)
            };
            if i == 0 {
                first_delta = d;
            }
            total += d;
            nl
        })
        .collect();
    let new = new_lines.join("\n");
    let mut out: Vec<char> = cs[..ls].to_vec();
    out.extend(new.chars());
    out.extend_from_slice(&cs[le..]);
    let na = (a as i64 + first_delta).max(ls as i64) as usize;
    let nb = (b as i64 + total).max(ls as i64) as usize;
    Some(Edit { text: collect(&out), sel: if a == b { (na, na) } else { (na, nb) } })
}

pub fn block_comment(text: &str, sel: (usize, usize), lang: &Lang) -> Option<Edit> {
    let (o, c) = lang.block_comment?;
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let inner: String = cs[a..b].iter().collect();
    let new = if inner.starts_with(o) && inner.ends_with(c) && inner.len() >= o.len() + c.len() {
        inner[o.len()..inner.len() - c.len()].trim().to_string()
    } else {
        format!("{o} {inner} {c}")
    };
    let mut out: Vec<char> = cs[..a].to_vec();
    out.extend(new.chars());
    out.extend_from_slice(&cs[b..]);
    Some(Edit { text: collect(&out), sel: (a, a + new.chars().count()) })
}

pub fn copy_lines(text: &str, sel: (usize, usize), down: bool) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let (ls, le) = sel_lines(&cs, a, b);
    let block: Vec<char> = cs[ls..le].to_vec();
    let mut out: Vec<char> = cs[..le].to_vec();
    out.push('\n');
    out.extend_from_slice(&block);
    out.extend_from_slice(&cs[le..]);
    let shift = if down { block.len() + 1 } else { 0 };
    Edit { text: collect(&out), sel: (sel.0 + shift, sel.1 + shift) }
}

pub fn move_lines(text: &str, sel: (usize, usize), down: bool) -> Option<Edit> {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let (ls, le) = sel_lines(&cs, a, b);
    let block: Vec<char> = cs[ls..le].to_vec();
    if down {
        if le >= cs.len() {
            return None;
        }
        let ne = line_end(&cs, le + 1);
        let next: Vec<char> = cs[le + 1..ne].to_vec();
        let mut out: Vec<char> = cs[..ls].to_vec();
        out.extend_from_slice(&next);
        out.push('\n');
        out.extend_from_slice(&block);
        out.extend_from_slice(&cs[ne..]);
        let d = next.len() + 1;
        Some(Edit { text: collect(&out), sel: (sel.0 + d, sel.1 + d) })
    } else {
        if ls == 0 {
            return None;
        }
        let ps = line_start(&cs, ls - 1);
        let prev: Vec<char> = cs[ps..ls - 1].to_vec();
        let mut out: Vec<char> = cs[..ps].to_vec();
        out.extend_from_slice(&block);
        out.push('\n');
        out.extend_from_slice(&prev);
        out.extend_from_slice(&cs[le..]);
        let d = prev.len() + 1;
        Some(Edit { text: collect(&out), sel: (sel.0 - d, sel.1 - d) })
    }
}

pub fn delete_lines(text: &str, sel: (usize, usize)) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    let (ls, mut le) = sel_lines(&cs, a, b);
    let mut start = ls;
    if le < cs.len() {
        le += 1;
    } else if start > 0 {
        start -= 1;
    }
    let mut out: Vec<char> = cs[..start].to_vec();
    out.extend_from_slice(&cs[le..]);
    let c = start.min(out.len());
    let c = line_start(&out, c);
    Edit { text: collect(&out), sel: (c, c) }
}

pub fn insert_line(text: &str, sel: (usize, usize), below: bool) -> Edit {
    let cs: Vec<char> = text.chars().collect();
    let a = sel.0.min(cs.len());
    let ls = line_start(&cs, a);
    let le = line_end(&cs, a);
    let indent: String = cs[ls..le].iter().take_while(|c| **c == ' ' || **c == '\t').collect();
    let n = indent.chars().count();
    if below {
        let mut out: Vec<char> = cs[..le].to_vec();
        out.push('\n');
        out.extend(indent.chars());
        let c = out.len();
        out.extend_from_slice(&cs[le..]);
        Edit { text: collect(&out), sel: (c, c) }
    } else {
        let mut out: Vec<char> = cs[..ls].to_vec();
        out.extend(indent.chars());
        out.push('\n');
        out.extend_from_slice(&cs[ls..]);
        Edit { text: collect(&out), sel: (ls + n, ls + n) }
    }
}

pub fn transform_case(text: &str, sel: (usize, usize), upper: bool) -> Option<Edit> {
    let cs: Vec<char> = text.chars().collect();
    let (a, b) = (sel.0.min(sel.1).min(cs.len()), sel.0.max(sel.1).min(cs.len()));
    if a == b {
        return None;
    }
    let s: String = cs[a..b].iter().collect();
    let t = if upper { s.to_uppercase() } else { s.to_lowercase() };
    let mut out: Vec<char> = cs[..a].to_vec();
    out.extend(t.chars());
    out.extend_from_slice(&cs[b..]);
    Some(Edit { text: collect(&out), sel: (a, a + t.chars().count()) })
}

pub fn trim_trailing(text: &str, sel: (usize, usize)) -> Edit {
    let t: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches([' ', '\t'])).collect();
    let nt = t.join("\n");
    let n = nt.chars().count();
    Edit { text: nt, sel: (sel.0.min(n), sel.1.min(n)) }
}

/// Re-indent C-like code by brace depth (ignores braces in strings/comments).
pub fn format_braces(text: &str, lang: &Lang, unit: &str) -> String {
    let spans = highlight::highlight(text, lang, false);
    let bytes = text.as_bytes();
    // mark code bytes that are real braces
    let mut is_code = vec![true; bytes.len()];
    for sp in spans.iter() {
        // CSS: `url(http://x)` is no `//` comment
        if lang.mode == highlight::Mode::Css && sp.tok == crate::theme::Tok::Comment && text[sp.start..].starts_with("//") && sp.start > 0 && bytes[sp.start - 1] == b':' {
            continue;
        }
        if matches!(sp.tok, crate::theme::Tok::String | crate::theme::Tok::Comment) {
            for b in is_code.iter_mut().take(sp.end).skip(sp.start) {
                *b = false;
            }
        }
    }
    let mut out = String::with_capacity(text.len() + 64);
    let mut depth: i32 = 0;
    let mut pos = 0usize;
    let mut in_block_comment = false;
    for line in text.split('\n') {
        let start = pos;
        pos += line.len() + 1;
        let trimmed = line.trim();
        // keep content of multi-line comments/strings with original relative indent
        let first_code = line.len() - line.trim_start().len();
        let line_is_code = start + first_code < bytes.len() && is_code[start + first_code];
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }
        if !line_is_code && in_block_comment {
            out.push_str(&unit.repeat(depth.max(0) as usize));
            out.push(' ');
            out.push_str(trimmed);
            out.push('\n');
            continue;
        }
        let mut opens = 0i32;
        let mut closes_first = 0i32;
        let mut seen_other = false;
        for (k, ch) in line.bytes().enumerate() {
            let gi = start + k;
            if gi >= is_code.len() || !is_code[gi] {
                if gi < is_code.len() && !ch.is_ascii_whitespace() {
                    seen_other = true;
                }
                continue;
            }
            match ch {
                b'{' | b'(' | b'[' => opens += 1,
                b'}' | b')' | b']' => {
                    if opens > 0 {
                        opens -= 1;
                    } else if !seen_other {
                        closes_first += 1;
                    } else {
                        opens -= 1;
                    }
                }
                b' ' | b'\t' => {}
                _ => seen_other = true,
            }
        }
        let this_depth = (depth - closes_first).max(0);
        let is_case = lang.id == "java" && (trimmed.starts_with("case ") || trimmed.starts_with("default:") || trimmed.starts_with("default ->"));
        let _ = is_case;
        out.push_str(&unit.repeat(this_depth as usize));
        out.push_str(trimmed);
        out.push('\n');
        depth = (this_depth + opens).max(0);
        let last_code = line.trim_end();
        in_block_comment = trimmed.starts_with("/*") && !last_code.ends_with("*/") || (in_block_comment && !last_code.ends_with("*/"));
    }
    out.pop(); // last '\n' added by the loop
    out
}

pub fn word_at(text: &str, ci: usize) -> Option<(usize, usize, String)> {
    let cs: Vec<char> = text.chars().collect();
    let is_w = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let i = ci.min(cs.len());
    let mut s = i;
    while s > 0 && is_w(cs[s - 1]) {
        s -= 1;
    }
    let mut e = i;
    while e < cs.len() && is_w(cs[e]) {
        e += 1;
    }
    if s == e {
        return None;
    }
    Some((s, e, cs[s..e].iter().collect()))
}

/// Matching bracket for the bracket before/after `ci` (char indices), skipping strings/comments.
pub fn match_bracket(text: &str, ci: usize, spans: &[highlight::Span]) -> Option<(usize, usize)> {
    let cs: Vec<char> = text.chars().collect();
    // char -> byte offsets for span lookup
    let mut byte_of = Vec::with_capacity(cs.len() + 1);
    let mut b = 0;
    for c in &cs {
        byte_of.push(b);
        b += c.len_utf8();
    }
    byte_of.push(b);
    let in_code = |i: usize| -> bool {
        let bo = byte_of[i];
        match spans.binary_search_by(|s| if s.end <= bo { std::cmp::Ordering::Less } else if s.start > bo { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }) {
            Ok(k) => !matches!(spans[k].tok, crate::theme::Tok::String | crate::theme::Tok::Comment),
            Err(_) => true,
        }
    };
    let pick = |i: usize| -> Option<usize> {
        let c = *cs.get(i)?;
        if "()[]{}".contains(c) && in_code(i) { Some(i) } else { None }
    };
    let at = if ci > 0 { pick(ci - 1).or_else(|| pick(ci)) } else { pick(ci) }?;
    let c = cs[at];
    let (open, close, fwd) = match c {
        '(' => ('(', ')', true),
        '[' => ('[', ']', true),
        '{' => ('{', '}', true),
        ')' => ('(', ')', false),
        ']' => ('[', ']', false),
        _ => ('{', '}', false),
    };
    let mut d = 0i32;
    if fwd {
        let mut i = at;
        while i < cs.len() {
            if cs[i] == open && in_code(i) {
                d += 1;
            } else if cs[i] == close && in_code(i) {
                d -= 1;
                if d == 0 {
                    return Some((at, i));
                }
            }
            i += 1;
        }
    } else {
        let mut i = at as i64;
        while i >= 0 {
            let u = i as usize;
            if cs[u] == close && in_code(u) {
                d += 1;
            } else if cs[u] == open && in_code(u) {
                d -= 1;
                if d == 0 {
                    return Some((at, u));
                }
            }
            i -= 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A binary file (e.g. an .exe) must never be overwritten, even after "editing" it.
    #[test]
    fn binary_is_never_saved() {
        let dir = std::env::temp_dir().join(format!("kav-bin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("tool.exe");
        let bytes: Vec<u8> = b"MZ\x90\x00\x03\x00\x00\x00binary".to_vec();
        std::fs::write(&f, &bytes).unwrap();
        let mut d = Document::open(1, &f).unwrap();
        assert!(d.read_only);
        d.text = "cript\n".into();
        d.dirty = true;
        assert!(d.save(true, true).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undo_redo() {
        let mut d = Document::new_untitled(1, 1);
        // typing quickly is one step, a pause starts the next
        for (i, c) in "abc".chars().enumerate() {
            d.text.push(c);
            d.mark_changed(0.1 * i as f64);
        }
        d.text.push_str(" def");
        d.mark_changed(5.0);
        d.text.push_str("\nnext line pasted here");
        d.mark_changed(5.1);
        assert!(d.undo(false));
        assert_eq!(d.text, "abc def");
        assert!(d.undo(false));
        assert_eq!(d.text, "abc");
        assert_eq!(d.pending_sel, Some((3, 3)));
        assert!(d.undo(false));
        assert_eq!(d.text, "");
        assert!(!d.undo(false));
        assert!(d.undo(true));
        assert_eq!(d.text, "abc");
        // a new edit drops the redo steps
        d.text.push('!');
        d.mark_changed(20.0);
        assert!(!d.undo(true));
        assert!(d.undo(false));
        assert_eq!(d.text, "abc");
    }

    #[test]
    fn backspace_deletes_to_tab_stop() {
        // 8 spaces: one backspace removes 4
        let e = backspace_indent("        x", (8, 8), 4).unwrap();
        assert_eq!((e.text.as_str(), e.sel.0), ("    x", 4));
        // 6 spaces: back to the tab stop at 4
        let e = backspace_indent("a     ", (6, 6), 4).unwrap();
        assert_eq!((e.text.as_str(), e.sel.0), ("a   ", 4));
        // a single space or a non-space before the cursor: normal backspace
        assert!(backspace_indent("ab c", (3, 3), 4).is_none());
        assert!(backspace_indent("abc", (3, 3), 4).is_none());
        // spaces after text only back to the stop
        let e = backspace_indent("ab      ", (8, 8), 4).unwrap();
        assert_eq!(e.text, "ab  ");
    }
}
