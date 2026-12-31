//! Diagrama de dependencias internas (Rust, Python, JS/TS)
use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke};
use std::{fs, path::{Path, PathBuf}};

pub struct Diagram { files: Vec<PathBuf>, names: Vec<String>, edges: Vec<(usize, usize)>, level: Vec<usize> }

fn scan(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut items: Vec<_> = rd.flatten().collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        if out.len() >= 150 { return }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || ["target", "node_modules", "venv", "__pycache__", "dist"].contains(&name.as_str()) { continue }
        let Ok(kind) = e.file_type() else { continue };
        let p = e.path();
        if kind.is_dir() { scan(&p, out) }
        else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["rs", "py", "js", "jsx", "ts", "tsx"].contains(&x)) {
            out.push(p)
        }
    }
}

fn ident(s: &str) -> String {
    s.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect()
}

fn imports(line: &str, ext: &str) -> Vec<String> {
    let l = line.trim();
    match ext {
        "rs" => {
            let l = l.strip_prefix("pub ").unwrap_or(l);
            l.strip_prefix("mod ").or_else(|| l.strip_prefix("use crate::")).map(ident).into_iter().collect()
        }
        "py" => {
            let last = |s: &str| ident(s.trim().rsplit('.').next().unwrap_or(""));
            if let Some((module, names)) = l.strip_prefix("from ").and_then(|r| r.split_once(" import ")) {
                std::iter::once(last(module)).chain(names.split(',').map(|n| ident(n.trim()))).collect()
            } else if let Some(r) = l.strip_prefix("import ") {
                r.split(',').map(|m| last(m.split(" as ").next().unwrap_or(""))).collect()
            } else { vec![] }
        }
        _ => {
            if !(l.starts_with("import ") || l.contains(" from ") || l.contains("require(")) { return vec![] }
            l.split(['\'', '"']).filter(|s| s.starts_with('.')).filter_map(|s| {
                Path::new(s).file_stem().map(|n| n.to_string_lossy().into_owned())
            }).collect()
        }
    }
}

/// Nombre con el que otros archivos importan a este
fn module_name(p: &Path) -> String {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
    if ["mod", "index", "__init__"].contains(&stem.as_str()) {
        if let Some(dir) = p.parent().and_then(Path::file_name) { return dir.to_string_lossy().into() }
    }
    stem
}

impl Diagram {
    pub fn build(root: &Path) -> Self {
        let mut files = vec![];
        scan(root, &mut files);
        let modules: Vec<String> = files.iter().map(|p| module_name(p)).collect();
        let names = files.iter().map(|p| p.strip_prefix(root).unwrap_or(p).display().to_string()).collect();
        let mut edges = vec![];
        for (i, f) in files.iter().enumerate() {
            let ext = f.extension().and_then(|x| x.to_str()).unwrap_or("");
            for name in fs::read_to_string(f).unwrap_or_default().lines().flat_map(|l| imports(l, ext)) {
                // mismo lenguaje; si hay varios, gana el de la misma carpeta
                let target = (0..files.len())
                    .filter(|&j| j != i && modules[j] == name && files[j].extension() == f.extension())
                    .max_by_key(|&j| files[j].parent() == f.parent());
                if let Some(j) = target {
                    if !edges.contains(&(i, j)) { edges.push((i, j)) }
                }
            }
        }
        let mut level = vec![0; files.len()];
        for _ in 0..8 {
            for &(a, b) in &edges { level[b] = level[b].max((level[a] + 1).min(7)) }
        }
        Diagram { files, names, edges, level }
    }

    fn mermaid(&self) -> String {
        let mut s = String::from("graph LR\n");
        for (i, n) in self.names.iter().enumerate() { s += &format!("  n{i}[\"{n}\"]\n") }
        for (a, b) in &self.edges { s += &format!("  n{a} --> n{b}\n") }
        s
    }

    /// Devuelve el archivo clickeado
    pub fn show(&self, ui: &mut egui::Ui) -> Option<PathBuf> {
        if ui.button("copiar Mermaid").clicked() { ui.output_mut(|o| o.copied_text = self.mermaid()) }
        ui.weak(format!("{} archivos, {} dependencias (máx. 150 archivos)", self.files.len(), self.edges.len()));
        let mut rows = [0usize; 8];
        let cells: Vec<(usize, usize)> = self.level.iter().map(|&l| { rows[l] += 1; (l, rows[l] - 1) }).collect();
        let size = vec2(8.0 * 240.0, *rows.iter().max().unwrap_or(&1) as f32 * 36.0 + 10.0);
        let mut clicked = None;
        egui::ScrollArea::both().show(ui, |ui| {
            let origin = ui.allocate_exact_size(size, Sense::hover()).0.min;
            let rects: Vec<Rect> = cells.iter().map(|&(x, y)| {
                Rect::from_min_size(origin + vec2(x as f32 * 240.0, y as f32 * 36.0), vec2(190.0, 26.0))
            }).collect();
            let color = ui.visuals().weak_text_color();
            for &(a, b) in &self.edges {
                let from = pos2(rects[a].right(), rects[a].center().y);
                let to = pos2(rects[b].left(), rects[b].center().y);
                ui.painter().line_segment([from, to], Stroke::new(1.0_f32, color));
                ui.painter().circle_filled(to, 3.5, color);
            }
            for (i, r) in rects.iter().enumerate() {
                let short = self.files[i].file_name().unwrap_or_default().to_string_lossy();
                if ui.put(*r, egui::Button::new(short)).on_hover_text(&self.names[i]).clicked() {
                    clicked = Some(self.files[i].clone());
                }
            }
        });
        clicked
    }
}
