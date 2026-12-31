//! Buscar/reemplazar, ir a línea, comentar y ejecutar
use eframe::egui::{self, Key};
use std::{fs, path::{Path, PathBuf}};

#[derive(Default)]
pub struct Finder {
    pub project: bool,
    pub grab: bool,
    query: String,
    replace: String,
    hits: Vec<(Option<PathBuf>, usize, String)>,
    searched: String,
}

fn matches<'a>(text: &'a str, q: &'a str) -> impl Iterator<Item = (usize, String)> + 'a {
    text.lines().enumerate().filter(move |(_, l)| l.contains(q))
        .map(|(n, l)| (n + 1, l.trim().chars().take(90).collect()))
}

impl Finder {
    /// Devuelve (archivo, línea) a donde saltar; None en archivo = el actual
    pub fn show(&mut self, ui: &mut egui::Ui, files: impl Fn() -> Vec<PathBuf>, root: &Path, text: &mut String)
        -> Option<(Option<PathBuf>, usize)> {
        let mut jump = None;
        ui.checkbox(&mut self.project, "en todo el proyecto");
        let r = ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("buscar  (:42 va a la línea)")
            .desired_width(f32::INFINITY));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if std::mem::take(&mut self.grab) { r.request_focus() }
        if let Some(line) = self.query.strip_prefix(':') {
            return line.parse().ok().filter(|_| enter).map(|n| (None, n));
        }
        if self.project {
            if enter && !self.query.is_empty() {
                self.searched = self.query.clone();
                self.hits = files().into_iter()
                    .filter(|p| fs::metadata(p).is_ok_and(|m| m.len() < 1_000_000))
                    .flat_map(|p| {
                        let t = fs::read_to_string(&p).unwrap_or_default();
                        matches(&t, &self.query).map(|(n, l)| (Some(p.clone()), n, l)).collect::<Vec<_>>()
                    })
                    .take(200).collect();
            }
        } else {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.replace).hint_text("reemplazar por"));
                if ui.button("reemplazar todo").clicked() && !self.query.is_empty() {
                    *text = text.replace(&self.query, &self.replace);
                }
            });
            self.searched = self.query.clone();
            self.hits = if self.query.is_empty() { vec![] } else {
                matches(text, &self.query).take(200).map(|(n, l)| (None, n, l)).collect()
            };
        }
        if !self.searched.is_empty() { ui.weak(format!("{} líneas (máx. 200)", self.hits.len())); }
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            for (path, n, line) in &self.hits {
                let name = path.as_ref().map(|p| p.strip_prefix(root).unwrap_or(p).display().to_string());
                if ui.selectable_label(false, format!("{}:{n}  {line}", name.unwrap_or_default())).clicked() {
                    jump = Some((path.clone(), *n));
                }
            }
        });
        jump
    }
}

/// Comenta o descomenta la línea del cursor; devuelve la nueva posición
pub fn toggle_comment(text: &mut String, cursor: usize, lang: &str) -> usize {
    let mark = match lang {
        "py" | "sh" | "rb" | "toml" | "yaml" | "yml" => "# ",
        "lua" | "sql" => "-- ",
        "rs" | "js" | "jsx" | "ts" | "tsx" | "c" | "h" | "cpp" | "go" | "java" => "// ",
        _ => return cursor,
    };
    let at = text.char_indices().nth(cursor).map_or(text.len(), |(i, _)| i);
    let start = text[..at].rfind('\n').map_or(0, |p| p + 1);
    let start = start + text[start..].len() - text[start..].trim_start_matches([' ', '\t']).len();
    let rest = &text[start..];
    let found = [mark, mark.trim_end()].into_iter().find(|m| rest.starts_with(m));
    match found {
        Some(m) => { text.replace_range(start..start + m.len(), ""); cursor.saturating_sub(m.len()) }
        None => { text.insert_str(start, mark); cursor + mark.len() }
    }
}

pub fn run_command(path: &Path) -> Option<String> {
    let quoted = format!("'{}'", path.display().to_string().replace('\'', "'\\''"));
    Some(match path.extension()?.to_str()? {
        "py" => format!("python3 {quoted}"),
        "js" => format!("node {quoted}"),
        "sh" => format!("bash {quoted}"),
        "rs" => "cargo run".into(),
        _ => return None,
    })
}
