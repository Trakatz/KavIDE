//! File operations shared by the GUI explorer and the TUI file list:
//! copy / cut / paste of files and folders and name checks (like VS Code).

use std::io;
use std::path::{Path, PathBuf};

/// Characters Windows does not allow in file names.
const BAD: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

/// Problem with a new name, or None when it can be used.
/// `dir` is the folder the name lives in, `own` the file being renamed (it may keep its name).
pub fn name_problem(dir: &Path, name: &str, own: Option<&Path>) -> Option<String> {
    let t = name.trim();
    if t.is_empty() {
        return Some("A file or folder name must be provided.".into());
    }
    if t.starts_with('/') || t.starts_with('\\') {
        return Some("A file or folder name cannot start with a slash.".into());
    }
    if let Some(c) = t.chars().find(|c| BAD.contains(c) || c.is_control()) {
        return Some(format!("The name contains the character '{c}', which is not allowed."));
    }
    if t.split(['/', '\\']).any(|p| !p.is_empty() && p.chars().all(|c| c == '.')) {
        return Some("'.' and '..' are not valid names.".into());
    }
    let p = dir.join(t);
    if p.exists() {
        let same = own.map(|o| o == p || o.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase()).unwrap_or(false);
        if !same {
            return Some(format!("{t} already exists here. Please choose a different name."));
        }
    }
    None
}

/// Free name for a copy in `dir`: "notes.txt" → "notes-copy.txt" → "notes-copy-2.txt".
/// Java files get a valid class name instead: "Main.java" → "MainCopy.java" → "MainCopy2.java".
pub fn unique_dest(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && !is_dir => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let java = ext == ".java";
    let (sep, word) = if java { ("", "Copy") } else { ("-", "copy") };
    let tag = format!("{sep}{word}");
    // a copy of a copy counts on: "Main-copy" → "Main-copy-2", not "Main-copy-copy"
    let base = match stem.strip_suffix(&tag) {
        Some(b) => b,
        None => match stem.rsplit_once(&tag) {
            Some((b, n)) if n.trim_start_matches('-').parse::<u32>().is_ok() => b,
            _ => stem,
        },
    };
    for n in 1.. {
        let cand = match (n, java) {
            (1, _) => format!("{base}{tag}{ext}"),
            (_, true) => format!("{base}{tag}{n}{ext}"),
            (_, false) => format!("{base}{tag}-{n}{ext}"),
        };
        let p = dir.join(cand);
        if !p.exists() {
            return p;
        }
    }
    unreachable!()
}

/// A copied .java file got a new name: rename the class inside so it still compiles
/// (whole-word replace of the old class name, e.g. `class Main` / `new Main()`).
pub fn fix_java_copy(from: &Path, to: &Path) {
    let is_java = |p: &Path| p.extension().map(|e| e == "java").unwrap_or(false);
    if !is_java(from) || !is_java(to) {
        return;
    }
    let (Some(old), Some(new)) = (from.file_stem().map(|s| s.to_string_lossy().to_string()), to.file_stem().map(|s| s.to_string_lossy().to_string())) else { return };
    if old == new || !new.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return;
    }
    let Ok(text) = std::fs::read_to_string(to) else { return };
    let cs: Vec<char> = text.chars().collect();
    let oc: Vec<char> = old.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let mut out = String::with_capacity(text.len() + 16);
    let mut i = 0;
    while i < cs.len() {
        if cs[i..].starts_with(&oc) && (i == 0 || !word(cs[i - 1])) && cs.get(i + oc.len()).map(|c| !word(*c)).unwrap_or(true) {
            out.push_str(&new);
            i += oc.len();
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    if out != text {
        let _ = std::fs::write(to, out);
    }
}

pub fn copy_recursive(from: &Path, to: &Path) -> io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_recursive(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Move a file or folder; falls back to copy + delete across drives.
pub fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_recursive(from, to)?;
    if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }
}

/// Folder that receives pasted files: the folder itself, or the parent of a file.
pub fn paste_dir(target: &Path) -> PathBuf {
    if target.is_dir() { target.to_path_buf() } else { target.parent().map(Path::to_path_buf).unwrap_or_else(|| target.to_path_buf()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_names() {
        let d = std::env::temp_dir().join(format!("kav-fileops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Main.java"), "public class Main {\n    Main m = new Main();\n    String MainX;\n}\n").unwrap();
        assert_eq!(unique_dest(&d, "Main.java", false), d.join("MainCopy.java"));
        std::fs::write(d.join("MainCopy.java"), "").unwrap();
        assert_eq!(unique_dest(&d, "Main.java", false), d.join("MainCopy2.java"));
        assert_eq!(unique_dest(&d, "MainCopy.java", false), d.join("MainCopy2.java"));
        std::fs::write(d.join("notes.txt"), "").unwrap();
        assert_eq!(unique_dest(&d, "notes.txt", false), d.join("notes-copy.txt"));
        std::fs::write(d.join("notes-copy.txt"), "").unwrap();
        assert_eq!(unique_dest(&d, "notes.txt", false), d.join("notes-copy-2.txt"));
        assert_eq!(unique_dest(&d, "Other.java", false), d.join("Other.java"));
        let to = d.join("MainCopy2.java");
        std::fs::copy(d.join("Main.java"), &to).unwrap();
        fix_java_copy(&d.join("Main.java"), &to);
        assert_eq!(std::fs::read_to_string(&to).unwrap(), "public class MainCopy2 {\n    MainCopy2 m = new MainCopy2();\n    String MainX;\n}\n");
        assert!(name_problem(&d, "Main.java", None).is_some());
        assert!(name_problem(&d, "Main.java", Some(&d.join("Main.java"))).is_none());
        assert!(name_problem(&d, "a?b", None).is_some());
        assert!(name_problem(&d, "", None).is_some());
        assert!(name_problem(&d, "pkg/New.java", None).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
