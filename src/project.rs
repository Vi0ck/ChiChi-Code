//! Proyectos recientes: una línea por proyecto, "raíz<TAB>archivo<TAB>archivo…"
use std::{fs, path::{Path, PathBuf}};

#[derive(Clone)]
pub struct Project { pub root: PathBuf, pub files: Vec<PathBuf> }

impl Project {
    pub fn name(&self) -> String {
        self.root.file_name().map_or_else(|| self.root.display().to_string(), |n| n.to_string_lossy().into())
    }
}

fn config() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/chichi-code/projects.txt"))
}

pub fn load() -> Vec<Project> {
    // si todavía no hay lista propia, toma la de la versión anterior (Filo)
    let text = config().and_then(|p| {
        let old = p.parent()?.parent()?.join("filo/projects.txt");
        fs::read_to_string(&p).or_else(|_| fs::read_to_string(old)).ok()
    }).unwrap_or_default();
    text.lines().filter_map(|l| {
        let mut parts = l.split('\t').map(PathBuf::from);
        let root = parts.next()?;
        root.is_dir().then(|| Project { root, files: parts.collect() })
    }).collect()
}

/// Pone el proyecto primero en la lista y la guarda.
pub fn remember(list: &mut Vec<Project>, root: &Path, files: Vec<PathBuf>) -> std::io::Result<()> {
    list.retain(|p| p.root != root);
    list.insert(0, Project { root: root.into(), files });
    list.truncate(15);
    let Some(path) = config() else { return Ok(()) };
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)? }
    let text: String = list.iter().map(|p| {
        let mut line = p.root.display().to_string();
        for f in &p.files { line.push('\t'); line.push_str(&f.display().to_string()) }
        line + "\n"
    }).collect();
    fs::write(path, text)
}
