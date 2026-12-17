//! VS Code "codicons" (CC-BY 4.0, see assets/CODICON-LICENSE.txt). The font is added as a
//! fallback to every font family, so these chars can be used inside any text.
#![allow(dead_code)]

pub const FILES: &str = "\u{eaf0}";
pub const SEARCH: &str = "\u{ea6d}";
pub const DEBUG_ALT: &str = "\u{eb91}";
pub const SETTINGS_GEAR: &str = "\u{eb51}";
pub const GEAR: &str = "\u{eaf8}";
pub const ACCOUNT: &str = "\u{eb99}";
pub const CHEVRON_RIGHT: &str = "\u{eab6}";
pub const CHEVRON_DOWN: &str = "\u{eab4}";
pub const CHEVRON_LEFT: &str = "\u{eab5}";
pub const CLOSE: &str = "\u{ea76}";
pub const CIRCLE_FILLED: &str = "\u{ea71}";
pub const NEW_FILE: &str = "\u{ea7f}";
pub const NEW_FOLDER: &str = "\u{ea80}";
pub const REFRESH: &str = "\u{eb37}";
pub const DISCARD: &str = "\u{eae2}";
pub const COLLAPSE_ALL: &str = "\u{eac5}";
pub const FOLDER: &str = "\u{ea83}";
pub const FOLDER_OPENED: &str = "\u{eaf7}";
pub const FILE: &str = "\u{ea7b}";
pub const FILE_CODE: &str = "\u{eae9}";
pub const FILE_MEDIA: &str = "\u{eaea}";
pub const FILE_ZIP: &str = "\u{eaef}";
pub const FILE_PDF: &str = "\u{eaeb}";
pub const FILE_BINARY: &str = "\u{eae8}";
pub const JSON: &str = "\u{eb0f}";
pub const MARKDOWN: &str = "\u{eb1d}";
pub const PLAY: &str = "\u{eb2c}";
pub const RUN_ALL: &str = "\u{eb9e}";
pub const DEBUG_START: &str = "\u{ead3}";
pub const DEBUG_STOP: &str = "\u{ead7}";
pub const TERMINAL: &str = "\u{ea85}";
pub const OUTPUT: &str = "\u{eb9d}";
pub const ERROR: &str = "\u{ea87}";
pub const WARNING: &str = "\u{ea6c}";
pub const INFO: &str = "\u{ea74}";
pub const BELL: &str = "\u{eaa2}";
pub const TRASH: &str = "\u{ea81}";
pub const EDIT: &str = "\u{ea73}";
pub const COPY: &str = "\u{ebcc}";
pub const ELLIPSIS: &str = "\u{ea7c}";
pub const KEBAB: &str = "\u{eb10}";
pub const SPLIT: &str = "\u{eb56}";
pub const LAYOUT_SIDEBAR: &str = "\u{ebf3}";
pub const LAYOUT_SIDEBAR_OFF: &str = "\u{ec02}";
pub const LAYOUT_PANEL: &str = "\u{ebf2}";
pub const LAYOUT_PANEL_OFF: &str = "\u{ec01}";
pub const SYMBOL_METHOD: &str = "\u{ea8c}";
pub const SYMBOL_FIELD: &str = "\u{eb5f}";
pub const SYMBOL_CLASS: &str = "\u{eb5b}";
pub const SYMBOL_KEYWORD: &str = "\u{eb62}";
pub const SYMBOL_VARIABLE: &str = "\u{ea88}";
pub const SYMBOL_SNIPPET: &str = "\u{eb66}";
pub const SYMBOL_INTERFACE: &str = "\u{eb61}";
pub const SYMBOL_CONSTANT: &str = "\u{eb5d}";
pub const SYMBOL_PROPERTY: &str = "\u{eb65}";
pub const SYMBOL_ENUM: &str = "\u{ea95}";
pub const SYMBOL_MODULE: &str = "\u{ea8b}";
pub const SYMBOL_TEXT: &str = "\u{ea93}";
pub const SYMBOL_NAMESPACE: &str = "\u{ea8b}";
pub const SYMBOL_COLOR: &str = "\u{eb5c}";
pub const CHECK: &str = "\u{eab2}";
pub const GO_TO_FILE: &str = "\u{ea94}";
pub const ARROW_UP: &str = "\u{eaa1}";
pub const ARROW_DOWN: &str = "\u{ea9a}";
pub const CASE_SENSITIVE: &str = "\u{eab1}";
pub const WHOLE_WORD: &str = "\u{eb7e}";
pub const REGEX: &str = "\u{eb38}";
pub const REPLACE: &str = "\u{eb3d}";
pub const REPLACE_ALL: &str = "\u{eb3c}";
pub const CLEAR_ALL: &str = "\u{eabf}";
pub const ADD: &str = "\u{ea60}";
pub const BOOK: &str = "\u{eaa4}";
pub const HOME: &str = "\u{eb06}";
pub const MENU: &str = "\u{eb94}";
pub const FILTER: &str = "\u{eaf1}";
pub const CHROME_MINIMIZE: &str = "\u{eaba}";
pub const CHROME_MAXIMIZE: &str = "\u{eab9}";
pub const CHROME_RESTORE: &str = "\u{eabb}";
pub const CHROME_CLOSE: &str = "\u{eab8}";
pub const COFFEE: &str = "\u{ec15}";
pub const PACKAGE: &str = "\u{eb29}";
pub const TOOLS: &str = "\u{eb6d}";
pub const CLOUD_DOWNLOAD: &str = "\u{eac2}";
pub const LIGHTBULB: &str = "\u{ea61}";
pub const CLOSE_ALL: &str = "\u{eac1}";
pub const SAVE: &str = "\u{eb4b}";
pub const SAVE_ALL: &str = "\u{eb49}";
pub const SYNC: &str = "\u{ea77}";
pub const HISTORY: &str = "\u{ea82}";
pub const PASS: &str = "\u{ebb3}";
pub const COLOR_MODE: &str = "\u{eac6}";
pub const CODE: &str = "\u{eac4}";
pub const PYTHON: &str = "\u{ec39}";
pub const RUBY: &str = "\u{eb48}";
pub const SCREEN_FULL: &str = "\u{eb4c}";
pub const EYE: &str = "\u{ea70}";
pub const PAINTCAN: &str = "\u{eb2a}";
pub const KEYBOARD: &str = "\u{ea65}";
pub const LIST_FLAT: &str = "\u{eb84}";
pub const PIN: &str = "\u{eb2b}";
pub const PINNED: &str = "\u{eba0}";
pub const LINK_EXTERNAL: &str = "\u{eb14}";
pub const QUESTION: &str = "\u{eb32}";
pub const ZOOM_IN: &str = "\u{eb81}";
pub const ZOOM_OUT: &str = "\u{eb82}";
pub const LIST_TREE: &str = "\u{eb86}";
pub const SYMBOL_STRUCTURE: &str = "\u{ea91}";
pub const SYMBOL_PARAMETER: &str = "\u{ea92}";

use egui::Color32;

/// Icon + color for a file name, roughly like VS Code's Seti icon theme.
/// 0 = colored, 1 = monochrome, 2 = none (set from `workbench.iconTheme`).
pub static ICON_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn file_icon(name: &str) -> (&'static str, Color32) {
    match ICON_MODE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => (file_icon_colored(name).0, Color32::from_gray(160)),
        2 => (" ", Color32::TRANSPARENT),
        _ => file_icon_colored(name),
    }
}

fn file_icon_colored(name: &str) -> (&'static str, Color32) {
    let lower = name.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    let c = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    match ext {
        "java" | "jav" => (COFFEE, c(0xf0883e)),
        "class" | "jar" => (COFFEE, c(0xb07a4a)),
        "kt" | "kts" => (FILE_CODE, c(0xa97bff)),
        "gradle" | "groovy" => (FILE_CODE, c(0x5fb2c6)),
        "xml" | "pom" | "fxml" | "iml" => (CODE, c(0xe37933)),
        "json" | "jsonc" => (JSON, c(0xcbcb41)),
        "md" | "markdown" => (MARKDOWN, c(0x519aba)),
        "js" | "mjs" | "cjs" => (FILE_CODE, c(0xcbcb41)),
        "jsx" | "tsx" => (FILE_CODE, c(0x519aba)),
        "ts" | "mts" => (FILE_CODE, c(0x3178c6)),
        "py" | "pyw" => (PYTHON, c(0x3d7ab8)),
        "rb" => (RUBY, c(0xcc3e44)),
        "rs" => (FILE_CODE, c(0xdea584)),
        "go" => (FILE_CODE, c(0x519aba)),
        "c" | "h" => (FILE_CODE, c(0x599eff)),
        "cpp" | "hpp" | "cc" | "cxx" => (FILE_CODE, c(0xa074c4)),
        "cs" => (FILE_CODE, c(0x8dc149)),
        "html" | "htm" => (CODE, c(0xe37933)),
        "css" | "scss" | "less" | "sass" => (SYMBOL_COLOR, c(0x519aba)),
        "yml" | "yaml" => (FILE, c(0xa074c4)),
        "toml" | "ini" | "properties" | "cfg" | "conf" | "env" => (GEAR, c(0x8f9bb3)),
        "sh" | "bash" | "zsh" | "ps1" | "psm1" | "bat" | "cmd" => (TERMINAL, c(0x8dc149)),
        "sql" => (FILE_CODE, c(0xf55385)),
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "ico" | "svg" | "webp" => (FILE_MEDIA, c(0xa074c4)),
        "zip" | "gz" | "tar" | "7z" | "rar" => (FILE_ZIP, c(0xcbcb41)),
        "pdf" => (FILE_PDF, c(0xcc3e44)),
        "exe" | "dll" | "so" | "bin" => (FILE_BINARY, c(0x8f9bb3)),
        "txt" | "log" => (FILE, c(0x8f9bb3)),
        "lock" => (FILE, c(0x8f9bb3)),
        _ => {
            if lower.starts_with(".git") {
                (FILE, c(0xe94e31))
            } else if lower == "dockerfile" {
                (FILE, c(0x519aba))
            } else {
                (FILE, c(0x8f9bb3))
            }
        }
    }
}
