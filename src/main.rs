#![windows_subsystem = "windows"]
//! Kav IDE - a lightweight, Java-focused code editor.

mod app;
mod commands;
mod controls;
mod tui;
mod completion;
mod document;
mod editor;
mod explorer;
mod fileops;
mod fonts;
mod highlight;
mod icons;
mod java;
mod jsonc;
mod palette;
mod paths;
mod prompt;
mod kavcli;
mod upath;
mod langapi;
mod project;
mod search;
mod settings;
mod selftest;
mod settings_ui;
mod terminal;
mod theme;
mod tools;
mod format;
mod update;
mod neofetch;
mod ui;
mod workbench;

fn app_icon() -> egui::IconData {
    // 64x64 rounded square in midnight blue with a light "K"-ish bracket glyph
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let r = 14.0;
            let cx = fx.clamp(r, n as f32 - r);
            let cy = fy.clamp(r, n as f32 - r);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let a = (r + 0.5 - d).clamp(0.0, 1.0);
            let t = fy / n as f32;
            let (mut cr, mut cg, mut cb) = (20.0 + 20.0 * t, 40.0 + 30.0 * t, 110.0 + 60.0 * (1.0 - t));
            // glyph: "<" chevron and a vertical bar => "K"
            let bar = (fx - 20.0).abs() < 4.0 && fy > 14.0 && fy < 50.0;
            let dy = (fy - 32.0).abs();
            let chev = (fx - (24.0 + dy)).abs() < 4.5 && fy > 14.0 && fy < 50.0;
            if bar || chev {
                cr = 230.0;
                cg = 238.0;
                cb = 255.0;
            }
            let i = (y * n + x) * 4;
            rgba[i] = cr as u8;
            rgba[i + 1] = cg as u8;
            rgba[i + 2] = cb as u8;
            rgba[i + 3] = (a * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

fn main() -> eframe::Result<()> {
    // `KavIDE.exe --prompt <code>`: the kavsh prompt (must be fast: no GUI, no settings)
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(|a| a == "--prompt").unwrap_or(false) {
        prompt::run(&argv[1..]);
        return Ok(());
    }
    // `KavIDE.exe --neofetch`: the neofetch command of the terminals
    if argv.first().map(|a| a == "--neofetch").unwrap_or(false) {
        neofetch::run(&argv[1..]);
        return Ok(());
    }
    // `KavIDE.exe --plan build|run|clean`: what kavsh's build/run/clean execute
    if argv.first().map(|a| a == "--plan").unwrap_or(false) {
        kavcli::run(&argv[1..]);
        return Ok(());
    }
    if let Ok(n) = std::env::var("KAV_FONTM") {
        for name in n.split(';') {
            if let Some((b, i)) = fonts::find_font(name) {
                let f = ttf_parser::Face::parse(&b, i).unwrap();
                println!("{name}: upm {} asc {} desc {} gap {} cap {:?} xh {:?} | typo {:?} {:?}", f.units_per_em(), f.ascender(), f.descender(), f.line_gap(), f.capital_height(), f.x_height(), f.typographic_ascender(), f.typographic_descender());
            }
        }
        return Ok(());
    }
    if std::env::var("KAV_FONTS").is_ok() {
        for e in fonts::index() {
            println!("{}{} | {}", e.family, if e.mono { " [mono]" } else { "" }, e.path.display());
        }
        return Ok(());
    }
    let settings = settings::Settings::load();
    paths::setup_portable_env(&settings.str("java.home"), settings.bool("tools.portable"));
    paths::setup_command_dir();
    let custom = settings.str("window.titleBarStyle") != "native";
    let mut size = egui::vec2(1360.0, 860.0);
    let mut pos: Option<egui::Pos2> = None;
    let mut maximized = false;
    if let Ok(t) = std::fs::read_to_string(paths::state_file()) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            if let Some(w) = v.get("window") {
                let g = |k: &str| w.get(k).and_then(|x| x.as_f64()).map(|x| x as f32);
                if let (Some(ww), Some(hh)) = (g("w"), g("h")) {
                    if ww > 400.0 && hh > 300.0 {
                        size = egui::vec2(ww, hh);
                    }
                }
                if let (Some(x), Some(y)) = (g("x"), g("y")) {
                    if x > -100.0 && y > -100.0 {
                        pos = Some(egui::pos2(x, y));
                    }
                }
                maximized = w.get("maximized").and_then(|x| x.as_bool()).unwrap_or(false);
            }
        }
    }
    let mut vp = egui::ViewportBuilder::default()
        .with_title(if paths::tui_exe() { "Kav IDE TUI" } else { "Kav IDE" })
        .with_inner_size(size)
        .with_min_inner_size([640.0, 400.0])
        .with_decorations(!custom)
        .with_maximized(maximized)
        .with_drag_and_drop(true)
        .with_icon(std::sync::Arc::new(app_icon()));
    if let Some(p) = pos {
        vp = vp.with_position(p);
    }
    let options = eframe::NativeOptions { viewport: vp, vsync: true, centered: pos.is_none(), ..Default::default() };
    eframe::run_native("Kav IDE", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, custom)))))
}
