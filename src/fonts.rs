//! Installed fonts: lookup by family name, an index of all installed families (for the font
//! picker), metric-based centering of the UI font and small rendered previews.

use egui::{FontData, FontDefinitions, FontFamily, FontTweak};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

const CODICON: &[u8] = include_bytes!("../assets/codicon.ttf");

fn font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(w) = std::env::var("WINDIR") {
        v.push(PathBuf::from(w).join("Fonts"));
    }
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
    }
    v.push(crate::paths::home().join("fonts"));
    v.push(PathBuf::from("/usr/share/fonts"));
    v.push(PathBuf::from("/Library/Fonts"));
    v
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase()
}

/// Well-known Windows font file names that don't match their family name.
fn alias(name: &str) -> &'static [&'static str] {
    match norm(name).as_str() {
        "consolas" => &["consola.ttf"],
        "couriernew" => &["cour.ttf"],
        "lucidaconsole" => &["lucon.ttf"],
        "segoeui" => &["segoeui.ttf"],
        "segoeuisemibold" => &["seguisb.ttf"],
        "segoeuisymbol" => &["seguisym.ttf"],
        "segoeuivariable" | "segoeuivariabletext" | "segoeuivariabledisplay" => &["SegUIVar.ttf"],
        "arial" => &["arial.ttf"],
        "tahoma" => &["tahoma.ttf"],
        "verdana" => &["verdana.ttf"],
        "calibri" => &["calibri.ttf"],
        "bahnschrift" => &["bahnschrift.ttf"],
        "cascadiacode" => &["CascadiaCode.ttf", "CascadiaCode-Regular.ttf"],
        "cascadiamono" => &["CascadiaMono.ttf", "CascadiaMono-Regular.ttf"],
        "jetbrainsmono" => &["JetBrainsMono-Regular.ttf", "JetBrainsMono[wght].ttf"],
        "firacode" => &["FiraCode-Regular.ttf", "FiraCode-VF.ttf"],
        "sourcecodepro" => &["SourceCodePro-Regular.ttf"],
        "dejavusansmono" => &["DejaVuSansMono.ttf"],
        _ => &[],
    }
}

// ---------------------------------------------------------------- font index

#[derive(Clone, Debug)]
pub struct FontEntry {
    pub family: String,
    pub path: PathBuf,
    pub index: u32,
    pub mono: bool,
}

static INDEX: OnceLock<Vec<FontEntry>> = OnceLock::new();

/// All installed font families (one regular face each). Scans on first use.
pub fn index() -> &'static [FontEntry] {
    INDEX.get_or_init(scan)
}

/// The index if it is already built (never blocks).
pub fn index_ready() -> Option<&'static [FontEntry]> {
    INDEX.get().map(|v| v.as_slice())
}

/// Build the index in the background so the font picker opens instantly.
pub fn warm_index_once() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        std::thread::spawn(|| {
            index();
        });
    });
}

fn be16(b: &[u8], o: usize) -> u16 {
    b.get(o..o + 2).map(|x| u16::from_be_bytes([x[0], x[1]])).unwrap_or(0)
}
fn be32(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]])).unwrap_or(0)
}

fn read_at(f: &mut std::fs::File, off: u64, len: usize) -> Option<Vec<u8>> {
    if len > 4 << 20 {
        return None;
    }
    f.seek(SeekFrom::Start(off)).ok()?;
    let mut v = vec![0u8; len];
    f.read_exact(&mut v).ok()?;
    Some(v)
}

/// Reads only the table directory + name/post/OS2 tables (fonts can be huge).
fn probe(path: &Path) -> Option<(String, bool, u16, bool)> {
    let mut f = std::fs::File::open(path).ok()?;
    let head = read_at(&mut f, 0, 16)?;
    let base = if &head[0..4] == b"ttcf" { be32(&read_at(&mut f, 12, 4)?, 0) as u64 } else { 0 };
    let hdr = read_at(&mut f, base, 12)?;
    let n = be16(&hdr, 4) as usize;
    if n == 0 || n > 200 {
        return None;
    }
    let recs = read_at(&mut f, base + 12, n * 16)?;
    let mut find = |tag: &[u8; 4]| -> Option<Vec<u8>> {
        for i in 0..n {
            let r = &recs[i * 16..i * 16 + 16];
            if &r[0..4] == tag {
                return read_at(&mut f, be32(r, 8) as u64, be32(r, 12) as usize);
            }
        }
        None
    };
    let name = find(b"name")?;
    let post = find(b"post");
    let os2 = find(b"OS/2");
    let table = ttf_parser::name::Table::parse(&name)?;
    let pick = |id: u16| -> Option<String> {
        let mut best: Option<(i32, String)> = None;
        for nm in table.names {
            if nm.name_id != id {
                continue;
            }
            let Some(s) = nm.to_string() else { continue };
            let score = if nm.language_id == 0x409 { 2 } else if nm.is_unicode() { 1 } else { 0 };
            if best.as_ref().map(|(b, _)| score > *b).unwrap_or(true) {
                best = Some((score, s));
            }
        }
        best.map(|b| b.1)
    };
    use ttf_parser::name_id;
    let family = pick(name_id::TYPOGRAPHIC_FAMILY).or_else(|| pick(name_id::FAMILY))?;
    let mono = post.as_ref().map(|p| be32(p, 12) != 0).unwrap_or(false);
    let weight = os2.as_ref().map(|o| be16(o, 4)).unwrap_or(400);
    let italic = os2.as_ref().map(|o| be16(o, 62) & 1 != 0).unwrap_or(false);
    Some((family, mono, weight, italic))
}

fn scan() -> Vec<FontEntry> {
    let mut best: std::collections::HashMap<String, (FontEntry, i32)> = std::collections::HashMap::new();
    for d in font_dirs() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
                continue;
            }
            let Some((family, mono, weight, italic)) = probe(&p) else { continue };
            if family.starts_with('@') || family.trim().is_empty() {
                continue;
            }
            // prefer the upright regular face of each family
            let score = -((weight as i32 - 400).abs()) - if italic { 1000 } else { 0 };
            let entry = FontEntry { family: family.clone(), path: p.clone(), index: 0, mono };
            match best.get(&family) {
                Some((_, s)) if *s >= score => {}
                _ => {
                    best.insert(family, (entry, score));
                }
            }
        }
    }
    let mut v: Vec<FontEntry> = best.into_values().map(|x| x.0).collect();
    v.sort_by_key(|e| e.family.to_lowercase());
    v
}

/// Find a font for a family name (or accept a direct path). Returns bytes + face index.
pub fn find_font(name: &str) -> Option<(Vec<u8>, u32)> {
    let name = name.trim().trim_matches(|c| c == '\'' || c == '"');
    if name.is_empty() {
        return None;
    }
    let p = PathBuf::from(name);
    if p.extension().is_some() && p.exists() {
        return std::fs::read(p).ok().map(|b| (b, 0));
    }
    let dirs = font_dirs();
    for d in &dirs {
        for a in alias(name) {
            let f = d.join(a);
            if f.exists() {
                return std::fs::read(f).ok().map(|b| (b, 0));
            }
        }
    }
    let want = norm(name);
    for d in &dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut candidates: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if ext != "ttf" && ext != "otf" {
                    return false;
                }
                let stem = norm(&p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                stem == want || stem == format!("{want}regular") || stem == format!("{want}wght") || stem == format!("{want}vf")
            })
            .collect();
        candidates.sort();
        if let Some(f) = candidates.first() {
            return std::fs::read(f).ok().map(|b| (b, 0));
        }
    }
    // real family names (from the font files themselves)
    let e = index().iter().find(|e| norm(&e.family) == want)?;
    std::fs::read(&e.path).ok().map(|b| (b, e.index))
}

/// egui sizes glyphs by the font's full box (ascent - descent), not by its em size, so every
/// font comes out at a different (too small) size and sits off-center. This tweak:
///  * scales the glyphs so 1 em == the font size (like VS Code / browsers),
///  * puts the visual middle of the text (between x-height and cap height) into the middle of
///    a row that is `row_factor` * font size high (egui puts the glyphs at the TOP of tall rows).
/// `row_factor` = None: the font's own row height.
pub fn tweak_for(bytes: &[u8], index: u32, user_offset: f32, row_factor: Option<f32>) -> FontTweak {
    let mut t = FontTweak { y_offset_factor: user_offset, ..Default::default() };
    let Ok(face) = ttf_parser::Face::parse(bytes, index) else { return t };
    let upm = face.units_per_em() as f32;
    let asc = face.ascender() as f32;
    let desc = face.descender() as f32; // negative
    let gap = face.line_gap() as f32;
    let h = asc - desc;
    if upm <= 0.0 || h <= 0.0 {
        return t;
    }
    let cap = face.capital_height().filter(|c| *c > 0).map(|c| c as f32).unwrap_or(upm * 0.7);
    let xh = face.x_height().filter(|c| *c > 0).map(|c| c as f32).unwrap_or(upm * 0.5);
    let s = (h / upm).clamp(0.8, 1.6);
    // height of the row the glyph is placed in (font units, egui units: font size == h)
    let row = match row_factor {
        Some(f) => f * h,
        None => h + gap,
    };
    // wanted baseline shift: visual middle -> middle of the row
    let d = row / 2.0 + s * (cap + xh) / 4.0 - asc;
    // egui itself shifts scaled glyphs by -(1 - s) * 0.5 * (ascent + descent)
    let factor = (d + (1.0 - s) * 0.5 * (asc + desc)) / (h * s);
    t.scale = s;
    t.y_offset_factor = factor + user_offset;
    t
}

pub fn ui_tweak(bytes: &[u8], index: u32, user_offset: f32) -> FontTweak {
    tweak_for(bytes, index, user_offset, None)
}

/// Build font definitions: UI font, editor font (centered in rows of `line_height` * size),
/// the TUI font (centered in its cells) and the icon font as fallback everywhere.
pub fn build(ui_family: &str, editor_family: &str, ui_offset: f32, line_height: f32, tui_family: &str) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let data = |bytes: &[u8], index: u32, tweak: FontTweak| {
        let mut d = FontData::from_owned(bytes.to_vec()).tweak(tweak);
        d.index = index;
        Arc::new(d)
    };

    let mut ui_fonts: Vec<String> = Vec::new();
    for name in ui_family.split(',').chain(std::iter::once("Segoe UI")) {
        if let Some((bytes, idx)) = find_font(name) {
            let key = format!("ui:{}", name.trim());
            defs.font_data.insert(key.clone(), data(&bytes, idx, ui_tweak(&bytes, idx, ui_offset)));
            ui_fonts.push(key);
            break;
        }
    }
    // editor font: the same face three times with different vertical placement
    let mut mono_fonts: Vec<String> = Vec::new();
    let mut editor_fonts: Vec<String> = Vec::new();
    for name in editor_family.split(',').chain(std::iter::once("Consolas")) {
        if let Some((bytes, idx)) = find_font(name) {
            defs.font_data.insert("mono:main".into(), data(&bytes, idx, tweak_for(&bytes, idx, 0.0, None)));
            defs.font_data.insert("editor:main".into(), data(&bytes, idx, tweak_for(&bytes, idx, 0.0, Some(line_height.max(1.0)))));
            mono_fonts.push("mono:main".into());
            editor_fonts.push("editor:main".into());
            break;
        }
    }
    // Consolas as a second fallback for box drawing etc. in the terminal
    if let Some((bytes, idx)) = find_font("Consolas") {
        defs.font_data.insert("mono:fallback".into(), data(&bytes, idx, tweak_for(&bytes, idx, 0.0, None)));
        mono_fonts.push("mono:fallback".into());
        editor_fonts.push("mono:fallback".into());
    }
    // TUI: a Nerd Font if one is installed, else the editor font; glyphs centered in the cell
    let mut tui_fonts: Vec<String> = Vec::new();
    let nerd = index().iter().find(|e| e.mono && e.family.to_lowercase().contains("nerd")).map(|e| e.family.clone());
    let tui_names: Vec<String> = tui_family.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).chain(nerd).chain(editor_family.split(',').map(|s| s.trim().to_string())).collect();
    for name in tui_names {
        if let Some((bytes, idx)) = find_font(&name) {
            defs.font_data.insert("tui:main".into(), data(&bytes, idx, tweak_for(&bytes, idx, 0.0, Some(TUI_CELL_H))));
            tui_fonts.push("tui:main".into());
            break;
        }
    }
    let mut bold: Vec<String> = Vec::new();
    let ui_name = ui_family.split(',').next().unwrap_or("").trim().to_string();
    let bold_name = if norm(&ui_name) == "segoeui" || ui_name.is_empty() { "Segoe UI Semibold".to_string() } else { format!("{ui_name} SemiBold") };
    if let Some((bytes, idx)) = find_font(&bold_name).or_else(|| find_font(&format!("{ui_name} Bold"))).or_else(|| find_font("Segoe UI Semibold")) {
        defs.font_data.insert("ui:bold".into(), data(&bytes, idx, ui_tweak(&bytes, idx, ui_offset)));
        bold.push("ui:bold".into());
    }
    // Symbol fallback for arrows, box drawing etc.
    if let Some((bytes, idx)) = find_font("Segoe UI Symbol") {
        defs.font_data.insert("symbols".into(), data(&bytes, idx, ui_tweak(&bytes, idx, 0.0)));
    }
    // icons: centered like the text they stand next to
    defs.font_data.insert("codicon".into(), data(CODICON, 0, FontTweak::default()));

    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    for (i, f) in ui_fonts.iter().enumerate() {
        prop.insert(i, f.clone());
    }
    prop.push("codicon".into());
    if defs.font_data.contains_key("symbols") {
        prop.push("symbols".into());
    }
    let prop_list = prop.clone();

    let mono = defs.families.entry(FontFamily::Monospace).or_default();
    for (i, f) in mono_fonts.iter().enumerate() {
        mono.insert(i, f.clone());
    }
    mono.push("codicon".into());
    if defs.font_data.contains_key("symbols") {
        mono.push("symbols".into());
    }
    let mono_list = mono.clone();

    let mut ed = editor_fonts;
    ed.push("codicon".into());
    if defs.font_data.contains_key("symbols") {
        ed.push("symbols".into());
    }
    defs.families.insert(editor_family_id(), ed);
    let mut tui = tui_fonts;
    tui.extend(mono_list.iter().cloned());
    defs.families.insert(tui_family_id(), tui);

    let mut bold_list = bold;
    bold_list.extend(prop_list.iter().cloned());
    defs.families.insert(FontFamily::Name("bold".into()), bold_list);
    defs.families.insert(FontFamily::Name("icons".into()), vec!["codicon".into()]);
    defs
}

/// Row height of the TUI grid as a multiple of the TUI font size.
pub const TUI_CELL_H: f32 = 1.35;

pub fn editor_family_id() -> FontFamily {
    FontFamily::Name("editor".into())
}

pub fn tui_family_id() -> FontFamily {
    FontFamily::Name("tui".into())
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

// ---------------------------------------------------------------- previews

/// Render `text` in the given font file into a white-on-transparent image (for the font picker).
pub fn render_preview(path: &Path, index: u32, text: &str, px: f32) -> Option<egui::ColorImage> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    let bytes = std::fs::read(path).ok()?;
    let font = FontRef::try_from_slice_and_index(&bytes, index).ok()?;
    let upm = font.units_per_em().unwrap_or(1000.0);
    let scale = PxScale::from(px * font.height_unscaled() / upm);
    let sf = font.as_scaled(scale);
    let asc = sf.ascent();
    let h = (asc - sf.descent()).ceil().max(1.0) as usize + 2;
    let mut x = 1.0f32;
    let mut glyphs = Vec::new();
    let mut prev = None;
    for c in text.chars() {
        let gid = font.glyph_id(c);
        if let Some(p) = prev {
            x += sf.kern(p, gid);
        }
        glyphs.push(gid.with_scale_and_position(scale, ab_glyph::point(x, asc + 1.0)));
        x += sf.h_advance(gid);
        prev = Some(gid);
        if x > 900.0 {
            break;
        }
    }
    let w = (x.ceil() as usize + 2).max(2);
    let mut alpha = vec![0u8; w * h];
    for g in glyphs {
        if let Some(og) = font.outline_glyph(g) {
            let b = og.px_bounds();
            og.draw(|gx, gy, c| {
                let px = b.min.x as i32 + gx as i32;
                let py = b.min.y as i32 + gy as i32;
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let i = py as usize * w + px as usize;
                    alpha[i] = alpha[i].max((c.clamp(0.0, 1.0) * 255.0) as u8);
                }
            });
        }
    }
    let pixels = alpha.into_iter().map(|a| egui::Color32::from_white_alpha(a)).collect();
    Some(egui::ColorImage { size: [w, h], pixels })
}
