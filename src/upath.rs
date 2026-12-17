//! Linux-style paths for the TUI commands (`:mv ./src/Main.java ./src/game/`).
//!
//! Like in a Linux shell, `Main.java` and `./Main.java` start in the current folder (the one the
//! files screen shows), `..` goes up one folder. `/src/Main.java` and `~/src/Main.java` start
//! in the project folder. Paths never leave the project.
//! Windows paths (`C:\...`, backslashes) are refused with a hint.

use std::path::{Component, Path, PathBuf};

/// Split a command line into arguments; "double" or 'single' quotes keep spaces.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for c in s.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => cur.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                has = true;
            }
            None if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            None => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Turn a Linux-style path into a real path inside `root`; relative paths start in `cwd`.
pub fn resolve(root: &Path, cwd: &Path, arg: &str) -> Result<PathBuf, String> {
    let a = arg.trim();
    if a.is_empty() {
        return Err("Empty path".into());
    }
    if a.contains('\\') || a.as_bytes().get(1) == Some(&b':') {
        return Err(format!("Use Linux-style paths like ./src/Main.java (not '{a}')"));
    }
    let (rest, mut out) = if let Some(r) = a.strip_prefix('~') {
        (r, root.to_path_buf())
    } else if a.starts_with('/') {
        (a, root.to_path_buf())
    } else if cwd.starts_with(root) {
        (a, cwd.to_path_buf())
    } else {
        (a, root.to_path_buf())
    };
    for part in rest.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if out.as_path() == root {
                    return Err(format!("'{a}' goes outside the project"));
                }
                out.pop();
            }
            p => out.push(p),
        }
    }
    Ok(out)
}

/// Show a real path the Linux way from the project folder: `~/src/Main.java` (`~` = project).
pub fn show(root: &Path, p: &Path) -> String {
    match p.strip_prefix(root) {
        Ok(r) if r.as_os_str().is_empty() => "~".into(),
        Ok(r) => {
            let parts: Vec<String> = r.components().filter_map(|c| if let Component::Normal(s) = c { Some(s.to_string_lossy().to_string()) } else { None }).collect();
            format!("~/{}", parts.join("/"))
        }
        Err(_) => p.display().to_string().replace('\\', "/"),
    }
}

/// Where `mv src dest` puts `src`: into `dest` when it is a folder (or ends with `/`),
/// else `dest` is the new name.
pub fn mv_target(src: &Path, dest_arg: &str, dest: &Path) -> PathBuf {
    let into = dest_arg.ends_with('/') || dest_arg == "." || dest_arg == "~" || dest_arg.ends_with("/.") || dest_arg.ends_with("..") || (dest.is_dir() && dest != src);
    match (into, src.file_name()) {
        (true, Some(n)) => dest.join(n),
        _ => dest.to_path_buf(),
    }
}

/// A .java file moved to another folder: make its `package` line match the new folder
/// (relative to the source root it is in). Returns the new package when it was changed.
pub fn fix_java_package(file: &Path, src_roots: &[PathBuf]) -> Option<String> {
    if file.extension().map(|e| e != "java").unwrap_or(true) {
        return None;
    }
    let root = src_roots.iter().filter(|r| file.starts_with(r)).max_by_key(|r| r.components().count())?;
    let dir = file.parent()?.strip_prefix(root).ok()?;
    let pkg: Vec<String> = dir.components().filter_map(|c| if let Component::Normal(s) = c { Some(s.to_string_lossy().to_string()) } else { None }).collect();
    if pkg.iter().any(|p| !p.chars().all(|c| c.is_alphanumeric() || c == '_') || p.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true)) {
        return None; // the folder names are no valid package
    }
    let pkg = pkg.join(".");
    let text = std::fs::read_to_string(file).ok()?;
    let lines: Vec<&str> = text.split('\n').collect();
    let at = lines.iter().position(|l| l.trim_start().starts_with("package ") && l.trim_end().ends_with(';'));
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    match (at, pkg.is_empty()) {
        (Some(i), true) => {
            out.remove(i);
            if out.get(i).map(|l| l.trim().is_empty()).unwrap_or(false) {
                out.remove(i);
            }
        }
        (Some(i), false) => {
            let cur = out[i].trim().trim_start_matches("package").trim().trim_end_matches(';').trim().to_string();
            if cur == pkg {
                return None;
            }
            let cr = if out[i].ends_with('\r') { "\r" } else { "" };
            out[i] = format!("package {pkg};{cr}");
        }
        (None, true) => return None,
        (None, false) => {
            let cr = if text.contains("\r\n") { "\r" } else { "" };
            out.insert(0, format!("package {pkg};{cr}"));
            out.insert(1, cr.to_string());
        }
    }
    let new = out.join("\n");
    if new == text {
        return None;
    }
    std::fs::write(file, new).ok()?;
    Some(if pkg.is_empty() { "(default package)".into() } else { pkg })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        let root = PathBuf::from("C:/P/Snake");
        let src = root.join("src");
        // relative paths start in the current folder, like in a shell
        assert_eq!(resolve(&root, &src, "MainCopy.java").unwrap(), src.join("MainCopy.java"));
        assert_eq!(resolve(&root, &src, "./Test/").unwrap(), src.join("Test"));
        assert_eq!(resolve(&root, &src, "../kav.json").unwrap(), root.join("kav.json"));
        assert_eq!(resolve(&root, &root, "./src/Main.java").unwrap(), src.join("Main.java"));
        // / and ~ start in the project folder
        assert_eq!(resolve(&root, &src, "/src/a/../Main.java").unwrap(), src.join("Main.java"));
        assert_eq!(resolve(&root, &src, "~/src/Main.java").unwrap(), src.join("Main.java"));
        assert_eq!(resolve(&root, &src, "~").unwrap(), root);
        assert!(resolve(&root, &src, "C:\\x\\y.java").is_err());
        assert!(resolve(&root, &src, "../../other").is_err());
        assert_eq!(show(&root, &src.join("Main.java")), "~/src/Main.java");
        assert_eq!(split_args("a.java \"my dir/b.java\"  c"), vec!["a.java", "my dir/b.java", "c"]);
    }

    #[test]
    fn package_fix() {
        let d = std::env::temp_dir().join(format!("kav-upath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let src = d.join("src");
        std::fs::create_dir_all(src.join("game/util")).unwrap();
        let f = src.join("game/util/A.java");
        std::fs::write(&f, "public class A {}\n").unwrap();
        assert_eq!(fix_java_package(&f, &[src.clone()]).as_deref(), Some("game.util"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "package game.util;\n\npublic class A {}\n");
        let g = src.join("A.java");
        std::fs::rename(&f, &g).unwrap();
        assert_eq!(fix_java_package(&g, &[src.clone()]).as_deref(), Some("(default package)"));
        assert_eq!(std::fs::read_to_string(&g).unwrap(), "public class A {}\n");
        assert!(mv_target(&g, "game/", &src.join("game")).ends_with("game/A.java"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
