mod diagram;
mod indent;
mod project;
mod style;
mod tools;

use eframe::egui::{self, text::{CCursor, CCursorRange}, Key, Modifiers};
use egui_extras::syntax_highlighting::{highlight, CodeTheme};
use std::{fs, collections::HashMap, path::{Path, PathBuf}, process::Command, sync::mpsc};

/// Desde cuántas líneas se dibuja solo un tramo, y de qué tamaño
const BIG: usize = 1500;
const WIN: usize = 600;

struct Doc { loaded: bool, id: u64, path: Option<PathBuf>, text: String, saved: String }

impl Doc {
    fn dirty(&self) -> bool { self.text != self.saved }
    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name())
            .map_or("sin título".into(), |n| n.to_string_lossy().into())
    }
    fn lang(&self) -> String {
        self.path.as_ref().and_then(|p| p.extension())
            .map_or("txt".into(), |e| e.to_string_lossy().to_lowercase())
    }
}

struct App {
    docs: Vec<Doc>,
    next_id: u64,
    panes: [usize; 2],
    focus: usize,
    split: bool,
    tree: bool,
    term: bool,
    root: PathBuf,
    cmd: String,
    out: String,
    running: usize,
    tx: mpsc::Sender<String>,
    rx: mpsc::Receiver<String>,
    status: String,
    confirm_close: Option<u64>,
    confirm_quit: bool,
    projects: Vec<project::Project>,
    diagram: Option<diagram::Diagram>,
    look: style::Style,
    restyle: bool,
    want_reqs: bool,
    cache: Cache,
    cached_at: f64,
    quick: Option<(String, Vec<PathBuf>)>,
    closed: Vec<PathBuf>,
    sparks: Vec<(usize, egui::Pos2, f64)>,
    finder: tools::Finder,
    finding: bool,
    jump: Option<(usize, usize)>,
    scroll: [f32; 2],
    window: [(u64, usize, usize); 2], // documento, primera línea, primer carácter
}

type Cache = HashMap<PathBuf, Vec<(PathBuf, bool)>>;

fn index(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= 5000 { return }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || ["target", "node_modules", "venv", "__pycache__"].contains(&name.as_str()) { continue }
        match e.file_type() {
            Ok(t) if t.is_dir() => index(&e.path(), out),
            Ok(t) if t.is_file() => out.push(e.path()),
            _ => {}
        }
    }
}

/// Las letras buscadas aparecen en orden
fn fuzzy(text: &str, query: &str) -> bool {
    let mut chars = text.chars().flat_map(char::to_lowercase);
    query.chars().flat_map(char::to_lowercase).all(|q| chars.any(|c| c == q))
}

impl App {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let mut app = App {
            docs: vec![], next_id: 0, panes: [0, 0], focus: 0, split: false,
            tree: true, term: false,
            root: std::env::current_dir().unwrap_or_else(|_| ".".into()),
            cmd: String::new(), out: String::new(), running: 0, tx, rx,
            status: String::new(), confirm_close: None, confirm_quit: false,
            projects: project::load(), diagram: None,
            look: style::load(), restyle: true, want_reqs: false,
            cache: Cache::new(), cached_at: 0.0, quick: None, closed: vec![], sparks: vec![],
            finder: Default::default(), finding: false, jump: None,
            scroll: [0.0; 2], window: [(0, 0, 0); 2],
        };
        let arg = std::env::args().nth(1).and_then(|a| fs::canonicalize(a).ok());
        match &arg {
            Some(p) if p.is_dir() => app.load(p.clone()),
            _ => {
                let last = app.projects.first().map(|p| p.root.clone());
                app.load(last.unwrap_or_else(|| app.root.clone()));
                if let Some(p) = arg { app.open(p) }
            }
        }
        app
    }

    fn load(&mut self, root: PathBuf) {
        let files = self.projects.iter().find(|p| p.root == root).map(|p| p.files.clone()).unwrap_or_default();
        self.root = root;
        self.docs.clear();
        self.panes = [0, 0];
        self.focus = 0;
        self.diagram = None;
        self.cache.clear();
        self.quick = None;
        for f in files.into_iter().filter(|f| f.is_file()) { self.open(f) }
        if self.docs.is_empty() { self.add(None, String::new()) }
    }

    fn remember(&mut self) {
        let files = self.docs.iter().filter_map(|d| d.path.clone()).collect();
        if let Err(e) = project::remember(&mut self.projects, &self.root, files) {
            self.status = format!("No se pudo guardar el proyecto: {e}");
        }
    }

    fn switch(&mut self, root: PathBuf) {
        if self.docs.iter().any(Doc::dirty) {
            self.status = "Guardá o descartá los cambios antes de cambiar de proyecto".into();
            return;
        }
        self.remember();
        self.load(root);
        self.remember();
    }

    fn add(&mut self, path: Option<PathBuf>, text: String) {
        self.next_id += 1;
        self.docs.push(Doc { loaded: true, id: self.next_id, path, saved: text.clone(), text });
        self.panes[self.focus] = self.docs.len() - 1;
    }

    fn open(&mut self, p: PathBuf) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&p)) {
            self.panes[self.focus] = i;
            return;
        }
        match fs::read_to_string(&p) {
            Ok(t) => self.add(Some(p), t),
            Err(e) => self.status = format!("No se pudo abrir: {e}"),
        }
    }

    fn ensure_loaded(&mut self, i: usize) {
        let d = &mut self.docs[i];
        if d.loaded { return }
        let Some(p) = &d.path else { return };
        match fs::read_to_string(p) {
            Ok(t) => { d.saved = t.clone(); d.text = t; d.loaded = true }
            Err(e) => self.status = format!("No se pudo recargar: {e}"),
        }
    }

    fn unload_hidden(&mut self) {
        let (panes, split) = (self.panes, self.split);
        for (i, d) in self.docs.iter_mut().enumerate() {
            let shown = i == panes[0] || (split && i == panes[1]);
            if !shown && d.loaded && !d.dirty() && d.path.as_ref().is_some_and(|p| p.is_file()) {
                d.text = String::new();
                d.saved = String::new();
                d.loaded = false;
            }
        }
    }

    fn save(&mut self) {
        if !self.docs[self.panes[self.focus]].loaded { return }
        let d = &mut self.docs[self.panes[self.focus]];
        let Some(p) = d.path.clone().or_else(|| rfd::FileDialog::new().save_file()) else { return };
        match fs::write(&p, &d.text) {
            Ok(()) => {
                d.path = Some(p);
                d.saved = d.text.clone();
                self.status = "Guardado".into();
                self.after_save();
            }
            Err(e) => self.status = format!("Error al guardar: {e}"),
        }
    }

    fn after_save(&mut self) {
        let Some(p) = &self.docs[self.panes[self.focus]].path else { return };
        if *p == style::path() { self.restyle = true }
        if p.extension().is_some_and(|e| e == "py") && self.root.join("requirements.txt").exists() {
            self.want_reqs = true;
        }
    }

    fn requirements(&mut self, ctx: &egui::Context) {
        let target = self.root.join("requirements.txt");
        if self.docs.iter().any(|d| d.path.as_ref() == Some(&target) && d.dirty()) {
            self.status = "Guardá requirements.txt antes de regenerarlo".into();
            return;
        }
        let (root, tx, ctx) = (self.root.clone(), self.tx.clone(), ctx.clone());
        self.running += 1;
        std::thread::spawn(move || {
            let res = match Command::new("python3").args(["-I", "-c", include_str!("reqs.py")]).arg(root).output() {
                Ok(o) => format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)),
                Err(e) => format!("No se pudo ejecutar python3: {e}\n"),
            };
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    fn apply_style(&mut self, ctx: &egui::Context) {
        self.look = style::load();
        let l = &self.look;
        let mut v = egui::Visuals::dark();
        v.panel_fill = l.panel;
        v.window_fill = l.panel;
        v.extreme_bg_color = l.bg;
        v.override_text_color = Some(l.fg);
        v.selection.bg_fill = l.accent;
        v.selection.stroke.color = l.fg;
        v.hyperlink_color = l.typing;
        v.text_cursor.stroke.color = l.typing;
        v.window_rounding = egui::Rounding::same(6.0);
        let line = egui::Color32::from_rgb(43, 43, 43);
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke.color = line;
        w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        w.hovered.weak_bg_fill = egui::Color32::from_rgb(42, 45, 46);
        w.hovered.bg_stroke = egui::Stroke::NONE;
        w.active.weak_bg_fill = egui::Color32::from_rgb(55, 55, 61);
        for x in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            x.rounding = egui::Rounding::same(2.0);
            x.expansion = 0.0;
        }
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(6.0, 3.0);
            s.spacing.button_padding = egui::vec2(8.0, 3.0);
        });
        if let Some(x) = l.show_tree { self.tree = x }
        if let Some(x) = l.show_term { self.term = x }
    }

    fn quick_open(&mut self, ctx: &egui::Context) {
        let Some((mut query, files)) = self.quick.take() else { return };
        let (mut chosen, mut visible) = (None, true);
        egui::Window::new("Abrir archivo").open(&mut visible).collapsible(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 60.0]).default_width(460.0).show(ctx, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut query).desired_width(f32::INFINITY));
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                r.request_focus();
                let hits = files.iter().filter_map(|p| {
                    let rel = p.strip_prefix(&self.root).unwrap_or(p).to_string_lossy();
                    fuzzy(&rel, &query).then(|| (p, rel))
                });
                for (n, (p, rel)) in hits.take(15).enumerate() {
                    if ui.selectable_label(n == 0, rel).clicked() || (n == 0 && enter) { chosen = Some(p.clone()) }
                }
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) { visible = false }
        match chosen {
            Some(p) => self.open(p),
            None if visible => self.quick = Some((query, files)),
            None => {}
        }
    }

    fn find_window(&mut self, ctx: &egui::Context) {
        if !self.finding { return }
        let mut visible = true;
        let mut jump = None;
        let root = self.root.clone();
        let files = || { let mut v = vec![]; index(&root, &mut v); v };
        let doc = &mut self.docs[self.panes[self.focus]];
        egui::Window::new("Buscar").open(&mut visible).default_width(520.0)
            .show(ctx, |ui| jump = self.finder.show(ui, files, &root, &mut doc.text));
        let jumped = jump.is_some();
        if let Some((path, line)) = jump {
            if let Some(p) = path { self.open(p) }
            self.jump = Some((self.focus, line));
        }
        self.finding = visible && !jumped && !ctx.input(|i| i.key_pressed(Key::Escape));
    }

    fn run_file(&mut self, ctx: &egui::Context) {
        self.save();
        let doc = &self.docs[self.panes[self.focus]];
        match doc.path.as_deref().filter(|_| !doc.dirty()).and_then(tools::run_command) {
            Some(c) => self.run_line(ctx, c),
            None => self.status = "No sé ejecutar este tipo de archivo".into(),
        }
    }

    fn run_line(&mut self, ctx: &egui::Context, line: String) {
        let typed = std::mem::replace(&mut self.cmd, line);
        self.term = true;
        self.run(ctx);
        self.cmd = typed;
    }

    fn close(&mut self, i: usize) {
        let d = &self.docs[i];
        if d.dirty() && self.confirm_close != Some(d.id) {
            self.confirm_close = Some(d.id);
            self.status = "Sin guardar: cerrá otra vez para descartar".into();
            return;
        }
        if let Some(p) = self.docs.remove(i).path { self.closed.push(p) }
        for p in &mut self.panes {
            if *p > i || *p >= self.docs.len() { *p = p.saturating_sub(1) }
        }
        if self.docs.is_empty() { self.add(None, String::new()) }
    }

    fn run(&mut self, ctx: &egui::Context) {
        let (cmd, root, tx, ctx) = (self.cmd.clone(), self.root.clone(), self.tx.clone(), ctx.clone());
        self.running += 1;
        std::thread::spawn(move || {
            let res = match Command::new("sh").arg("-c").arg(&cmd).current_dir(root).output() {
                Ok(o) => format!("$ {cmd}\n{}{}[{}]\n",
                    String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr), o.status),
                Err(e) => format!("$ {cmd}\n{e}\n"),
            };
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::T)) {
            if let Some(p) = self.closed.pop() { self.open(p) }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::F)) {
            self.finding = true;
            self.finder.grab = true;
            self.finder.project = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) { self.run_file(ctx) }
        let hit = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if hit(Key::S) { self.save() }
        if hit(Key::F) {
            self.finding = true;
            self.finder.grab = true;
            self.finder.project = false;
        }
        if hit(Key::G) {
            self.finding = true;
            self.finder.grab = true;
        }
        if hit(Key::P) {
            let mut files = vec![];
            index(&self.root, &mut files);
            self.quick = Some((String::new(), files));
        }
        if hit(Key::R) {
            self.want_reqs = true;
            self.term = true;
        }
        if hit(Key::N) { self.add(None, String::new()) }
        if hit(Key::O) {
            if let Some(p) = rfd::FileDialog::new().pick_file() { self.open(p) }
        }
        if hit(Key::W) { self.close(self.panes[self.focus]) }
        if hit(Key::B) { self.tree = !self.tree }
        if hit(Key::J) { self.term = !self.term }
        if hit(Key::D) {
            self.diagram = match self.diagram { Some(_) => None, None => Some(diagram::Diagram::build(&self.root)) };
        }
        if hit(Key::Backslash) {
            self.split = !self.split;
            self.focus = 0;
        }
        if hit(Key::PageDown) {
            self.panes[self.focus] = (self.panes[self.focus] + 1) % self.docs.len();
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui, pane: usize) {
        let i = self.panes[pane];
        let lang = self.docs[i].lang();
        let id = egui::Id::new(("ed", self.docs[i].id, pane));
        self.ensure_loaded(i);
        if !self.docs[i].loaded { ui.weak("No se pudo cargar el archivo"); return }

        let size = self.look.font_size;
        let row = ui.fonts(|f| f.row_height(&egui::FontId::monospace(size)));
        let height = ui.available_height();
        let doc_id = self.docs[i].id;
        let total = self.docs[i].text.split('\n').count();
        let jump_to = self.jump.filter(|j| j.0 == pane)
            .map(|j| (j.1.clamp(1, total) - 1) as f32 * row)
            .map(|y| (y - height / 2.0).max(0.0));
        let first = (jump_to.unwrap_or(self.scroll[pane]) / row) as usize;
        let visible = (height / row) as usize + 1;
        let (old_doc, old_start, old_char) = self.window[pane];
        let keep = old_doc == doc_id && (old_start == 0 || first >= old_start + 50)
            && first + visible + 50 <= old_start + WIN && old_start < total;
        let start = if total <= BIG { 0 } else if keep { old_start }
            else { first.min(total - 1).saturating_sub(200) / 50 * 50 };
        let end = if total <= BIG { total } else { (start + WIN).min(total) };
        let text = &mut self.docs[i].text;
        let (from, to, start_char) = if total <= BIG { (0, text.len(), 0) } else {
            let mut breaks = text.match_indices('\n').map(|(p, _)| p);
            let from = if start == 0 { 0 } else { breaks.nth(start - 1).map_or(0, |p| p + 1) };
            let to = text[from..].match_indices('\n').nth(end - start - 1).map_or(text.len(), |(p, _)| from + p);
            (from, to, text[..from].chars().count())
        };
        let mut buf = if total <= BIG { std::mem::take(text) } else { text[from..to].to_string() };
        // al mover el tramo, el cursor conserva su lugar y se reinicia el deshacer
        if old_doc == doc_id && old_start != start {
            if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
                if let Some(r) = st.cursor.char_range() {
                    match (old_char + r.primary.index).checked_sub(start_char).filter(|n| *n <= buf.chars().count()) {
                        Some(n) => st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(n)))),
                        None => ui.memory_mut(|m| m.surrender_focus(id)),
                    }
                }
                st.set_undoer(Default::default());
                st.store(ui.ctx(), id);
            }
        }
        self.window[pane] = (doc_id, start, start_char);
        let mut typed = false;
        if ui.memory(|m| m.has_focus(id)) {
            typed = self.look.animate && ui.input(|i| i.events.iter().any(|e| matches!(e,
                egui::Event::Text(_) | egui::Event::Key { key: Key::Enter | Key::Backspace | Key::Tab, pressed: true, .. })));
            self.focus = pane;
            auto_indent(ui.ctx(), id, &mut buf, &lang);
            if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Slash)) {
                if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
                    if let Some(r) = st.cursor.char_range() {
                        let at = tools::toggle_comment(&mut buf, r.primary.index, &lang);
                        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
                        st.store(ui.ctx(), id);
                    }
                }
            }
        }
        ui.weak(self.docs[i].name());
        let theme = CodeTheme::from_memory(ui.ctx());
        let mut layouter = |ui: &egui::Ui, s: &str, _w: f32| {
            let mut job = highlight(ui.ctx(), &theme, s, &lang);
            job.wrap.max_width = f32::INFINITY;
            for part in &mut job.sections { part.format.font_id = egui::FontId::monospace(size) }
            ui.fonts(|f| f.layout_job(job))
        };
        let text = &mut buf;
        let mut area = egui::ScrollArea::both().id_source(id.with("scroll")).auto_shrink(false);
        if let Some(y) = jump_to { area = area.vertical_scroll_offset(y) }
        let scrolled = area.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(start as f32 * row);
            ui.horizontal_top(|ui| {
                let lines = text.split('\n').count();
                let nums: Vec<String> = (start + 1..=start + lines).map(|n| format!("{n:>4}")).collect();
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(nums.join("\n")).font(egui::FontId::monospace(size)).weak());
                });
                let out = egui::TextEdit::multiline(text).id(id).code_editor().frame(false)
                    .desired_width(f32::INFINITY).desired_rows(40).layouter(&mut layouter).show(ui);
                if out.response.clicked() { self.focus = pane }
                if let Some((_, line)) = self.jump.filter(|j| j.0 == pane) {
                    let at = text.split_inclusive('\n').take(line.saturating_sub(start + 1)).map(|l| l.chars().count()).sum();
                    let c = out.galley.from_ccursor(CCursor::new(at));
                    let rect = out.galley.pos_from_cursor(&c).translate(out.galley_pos.to_vec2());
                    ui.scroll_to_rect(rect, Some(egui::Align::Center));
                    let mut st = out.state.clone();
                    st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
                    st.store(ui.ctx(), id);
                    out.response.request_focus();
                    self.jump = None;
                }

                // destello de tipeo junto al cursor
                let now = ui.input(|i| i.time);
                self.sparks.retain(|s| now - s.2 < 0.4);
                if let Some(c) = out.cursor_range.filter(|_| typed) {
                    let at = out.galley.pos_from_cursor(&c.primary).translate(out.galley_pos.to_vec2());
                    self.sparks.push((pane, at.center(), now));
                }
                for &(_, p, t) in self.sparks.iter().filter(|s| s.0 == pane) {
                    let k = ((now - t) / 0.4) as f32;
                    let glow = self.look.typing.gamma_multiply(0.35 * (1.0 - k));
                    ui.painter().rect_filled(egui::Rect::from_center_size(p, egui::vec2(2.0 + 8.0 * k, size * 1.3)), 2.0, glow);
                    ui.ctx().request_repaint();
                }
            });
            ui.add_space(total.saturating_sub(end) as f32 * row);
        });
        if scrolled.state.offset.y != self.scroll[pane] {
            self.scroll[pane] = scrolled.state.offset.y;
            ui.ctx().request_repaint();
        }
        let text = &mut self.docs[i].text;
        if total <= BIG { *text = buf } else if text[from..to] != buf { text.replace_range(from..to, &buf) }
    }
}

fn auto_indent(ctx: &egui::Context, id: egui::Id, text: &mut String, lang: &str) {
    let Some(mut state) = egui::TextEdit::load_state(ctx, id) else { return };
    let Some(range) = state.cursor.char_range() else { return };
    let (a, b) = (range.primary.index, range.secondary.index);
    let (start, end) = (a.min(b), a.max(b));
    let byte = |s: &str, n: usize| s.char_indices().nth(n).map_or(s.len(), |(i, _)| i);
    let (s, e) = (byte(text, start), byte(text, end));
    let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));

    let cursor = if key(Key::Enter) {
        let (ins, adv) = indent::newline(&text[..s], &text[e..], lang);
        text.replace_range(s..e, &ins);
        start + adv
    } else if key(Key::Tab) {
        let unit = indent::unit(lang);
        text.replace_range(s..e, unit);
        start + unit.len()
    } else {
        // Al escribir un cierre en una línea vacía, baja un nivel
        let closing = ctx.input(|i| i.events.iter().any(|ev|
            matches!(ev, egui::Event::Text(t) if t == "}" || t == "]" || t == ")")));
        let line = text[..s].rfind('\n').map_or(0, |p| p + 1);
        let unit = indent::unit(lang);
        if !(closing && start == end && text[line..s].trim().is_empty() && text[line..s].ends_with(unit)) {
            return;
        }
        text.replace_range(s - unit.len()..s, "");
        start - unit.len()
    };
    state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
    state.store(ctx, id);
}

fn tree(ui: &mut egui::Ui, dir: &Path, cache: &mut Cache, open: &mut Option<PathBuf>) {
    let items = cache.entry(dir.into()).or_insert_with(|| {
        let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten()
            .map(|e| (e.path(), e.path().is_dir())).collect();
        v.sort_by_key(|(p, d)| (!d, p.clone()));
        v
    }).clone();
    for (p, is_dir) in items {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if name.starts_with('.') || name == "target" || name == "node_modules" { continue }
        if is_dir {
            egui::CollapsingHeader::new(name).id_source(&p).show(ui, |ui| tree(ui, &p, cache, open));
        } else if ui.selectable_label(false, name).clicked() {
            *open = Some(p);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        while let Ok(o) = self.rx.try_recv() {
            self.status = o.lines().next().unwrap_or("").chars().take(80).collect();
            self.out.push_str(&o);
            self.running -= 1;
            self.cache.clear();
            let target = self.root.join("requirements.txt");
            for d in self.docs.iter_mut().filter(|d| d.path.as_ref() == Some(&target) && !d.dirty()) {
                if let Ok(t) = fs::read_to_string(&target) { d.saved = t.clone(); d.text = t; }
            }
        }
        if std::mem::take(&mut self.restyle) { self.apply_style(ctx) }
        let now = ctx.input(|i| i.time);
        if now - self.cached_at > 2.0 {
            self.cache.clear();
            self.cached_at = now;
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.confirm_quit && self.docs.iter().any(Doc::dirty)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_quit = true;
            self.status = "Hay cambios sin guardar: cerrá otra vez para salir".into();
        }
        if ctx.input(|i| i.viewport().close_requested())
            && (self.confirm_quit || !self.docs.iter().any(Doc::dirty))
        {
            self.remember();
        }
        self.shortcuts(ctx);
        if std::mem::take(&mut self.want_reqs) { self.requirements(ctx) }
        self.quick_open(ctx);
        self.find_window(ctx);

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.weak(self.docs[self.panes[self.focus]].lang());
                ui.label(&self.status);
            });
        });

        egui::SidePanel::left("activity").exact_width(44.0).resizable(false).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                let icon = |ui: &mut egui::Ui, t: &str, tip: &str| {
                    ui.add(egui::Button::new(egui::RichText::new(t).size(20.0)).frame(false)).on_hover_text(tip).clicked()
                };
                if icon(ui, "📄", "Explorador  Ctrl+B") { self.tree = !self.tree }
                if icon(ui, "🔍", "Buscar archivo  Ctrl+P") {
                    let mut files = vec![];
                    index(&self.root, &mut files);
                    self.quick = Some((String::new(), files));
                }
                if icon(ui, "🔀", "Diagrama  Ctrl+D") { self.diagram = Some(diagram::Diagram::build(&self.root)) }
                if icon(ui, "▶", "Ejecutar archivo  F5") { self.run_file(ctx) }
                if icon(ui, "git", "Estado de git") { self.run_line(ctx, "git status -sb && git diff --stat".into()) }
                if icon(ui, "💻", "Comandos  Ctrl+J") { self.term = !self.term }
                if icon(ui, "⚙", "Estilo") {
                    match style::ensure() {
                        Ok(p) => self.open(p),
                        Err(e) => self.status = e.to_string(),
                    }
                }
            });
        });

        if self.tree {
            let mut open = None;
            let mut switch = None;
            let side = if self.look.tree_right { egui::panel::Side::Right } else { egui::panel::Side::Left };
            let width = self.look.tree_width;
            egui::SidePanel::new(side, egui::Id::new(("tree", width as u32))).default_width(width).show(ctx, |ui| {
                ui.weak("EXPLORADOR");
                let current = project::Project { root: self.root.clone(), files: vec![] };
                egui::ComboBox::from_id_source("proj").selected_text(current.name()).width(180.0).show_ui(ui, |ui| {
                    for p in &self.projects {
                        if ui.selectable_label(p.root == self.root, p.name())
                            .on_hover_text(p.root.display().to_string()).clicked() && p.root != self.root
                        {
                            switch = Some(p.root.clone());
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("abrir proyecto").clicked() { switch = rfd::FileDialog::new().pick_folder() }
                    if ui.button("diagrama").clicked() { self.diagram = Some(diagram::Diagram::build(&self.root)) }
                });
                ui.separator();
                egui::ScrollArea::both().auto_shrink(false)
                    .show(ui, |ui| tree(ui, &self.root, &mut self.cache, &mut open));
            });
            if let Some(p) = open { self.open(p) }
            if let Some(p) = switch { self.switch(p) }
        }

        if let Some(d) = &self.diagram {
            let (mut visible, mut clicked) = (true, None);
            egui::Window::new("Diagrama del proyecto").open(&mut visible).default_size([720.0, 460.0])
                .show(ctx, |ui| clicked = d.show(ui));
            if let Some(p) = clicked { self.open(p) }
            if !visible { self.diagram = None }
        }

        let frame = egui::Frame::none().fill(self.look.panel);
        egui::TopBottomPanel::top("tabs").frame(frame).show(ctx, |ui| {
            let (mut select, mut close) = (None, None);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (i, d) in self.docs.iter().enumerate() {
                    let active = self.panes[self.focus] == i;
                    let mark = if d.dirty() { "  •" } else { "" };
                    let fill = if active { self.look.bg } else { self.look.panel };
                    let r = ui.add(egui::Button::new(format!("  {}{mark}", d.name()))
                        .fill(fill).rounding(0.0).min_size(egui::vec2(0.0, 32.0)));
                    let x = ui.add(egui::Button::new("×").fill(fill).rounding(0.0).min_size(egui::vec2(24.0, 32.0)));
                    if active {
                        let span = egui::Rangef::new(r.rect.left(), x.rect.right());
                        ui.painter().hline(span, r.rect.top() + 1.0, egui::Stroke::new(2.0_f32, self.look.typing));
                    }
                    if r.clicked() { select = Some(i) }
                    if r.middle_clicked() || x.clicked() { close = Some(i) }
                }
            });
            if let Some(i) = select { self.panes[self.focus] = i }
            if let Some(i) = close { self.close(i) }
        });

        if self.term {
            egui::TopBottomPanel::bottom("term").resizable(true).default_height(self.look.term_height).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut self.cmd).hint_text("comando…"));
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.cmd.is_empty() {
                        self.run(ctx);
                        self.cmd.clear();
                        r.request_focus();
                    }
                    if self.running > 0 { ui.spinner(); }
                    if ui.button("limpiar").clicked() { self.out.clear() }
                });
                egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true)
                    .show(ui, |ui| ui.monospace(&self.out));
            });
        }

        if self.split {
            egui::SidePanel::right("split").resizable(true)
                .default_width(ctx.available_rect().width() / 2.0)
                .frame(egui::Frame::side_top_panel(&ctx.style()).fill(self.look.bg))
                .show(ctx, |ui| self.editor(ui, 1));
        }
        let frame = egui::Frame::central_panel(&ctx.style()).fill(self.look.bg);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| self.editor(ui, 0));
        self.unload_hidden();
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 760.0])
            .with_app_id("chichi-code")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("Chichi code", options, Box::new(|_| Ok(Box::new(App::new()))))
}
