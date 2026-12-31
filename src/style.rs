//! Subconjunto de CSS para el aspecto y los paneles (~/.config/chichi-code/style.css)
use eframe::egui::Color32;
use std::path::PathBuf;

const DEFAULT: &str = "/* Guardá este archivo para aplicar los cambios */
editor   { background: #141414; color: #cccccc; font-size: 14px; }
panel    { background: #0c0c0c; }
accent   { color: #264f78; }
typing   { color: #c586c0; display: flex; }
tree     { position: left; width: 200px; display: flex; }
terminal { height: 180px; display: none; }
";

pub struct Style {
    pub bg: Color32, pub panel: Color32, pub fg: Color32, pub accent: Color32,
    pub typing: Color32, pub animate: bool,
    pub font_size: f32, pub tree_right: bool, pub tree_width: f32, pub term_height: f32,
    pub show_tree: Option<bool>, pub show_term: Option<bool>,
}

pub fn path() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".config/chichi-code/style.css")
}

pub fn ensure() -> std::io::Result<PathBuf> {
    let p = path();
    if !p.exists() {
        if let Some(d) = p.parent() { std::fs::create_dir_all(d)? }
        std::fs::write(&p, DEFAULT)?;
    }
    Ok(p)
}

fn color(v: &str) -> Option<Color32> {
    let h = v.strip_prefix('#').filter(|h| h.len() == 6)?;
    let n = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

pub fn load() -> Style {
    let mut s = Style {
        bg: Color32::from_rgb(20, 20, 20), panel: Color32::from_rgb(12, 12, 12),
        fg: Color32::from_rgb(204, 204, 204), accent: Color32::from_rgb(38, 79, 120),
        typing: Color32::from_rgb(197, 134, 192), animate: true,
        font_size: 14.0, tree_right: false, tree_width: 200.0, term_height: 180.0,
        show_tree: None, show_term: None,
    };
    let mut css = std::fs::read_to_string(path()).unwrap_or_default();
    while let Some(a) = css.find("/*") {
        let b = css[a..].find("*/").map_or(css.len(), |b| a + b + 2);
        css.replace_range(a..b, "");
    }
    for block in css.split('}') {
        let Some((sel, body)) = block.split_once('{') else { continue };
        for (k, v) in body.split(';').filter_map(|d| d.split_once(':')) {
            let (k, v) = (k.trim(), v.trim());
            let px = v.trim_end_matches("px").parse::<f32>().ok();
            match (sel.trim(), k) {
                ("editor", "background") => s.bg = color(v).unwrap_or(s.bg),
                ("editor", "color") => s.fg = color(v).unwrap_or(s.fg),
                ("editor", "font-size") => s.font_size = px.unwrap_or(14.0).clamp(8.0, 40.0),
                ("panel", "background") => s.panel = color(v).unwrap_or(s.panel),
                ("accent", "color") => s.accent = color(v).unwrap_or(s.accent),
                ("typing", "color") => s.typing = color(v).unwrap_or(s.typing),
                ("typing", "display") => s.animate = v != "none",
                ("tree", "position") => s.tree_right = v == "right",
                ("tree", "width") => s.tree_width = px.unwrap_or(200.0).clamp(100.0, 600.0),
                ("tree", "display") => s.show_tree = Some(v != "none"),
                ("terminal", "height") => s.term_height = px.unwrap_or(180.0).clamp(60.0, 600.0),
                ("terminal", "display") => s.show_term = Some(v != "none"),
                _ => {}
            }
        }
    }
    s
}
