mod canvas;
mod files;
mod inline;
mod latex;
mod math;
mod model;
mod panels;
use anyhow::{Context as _, Result};
use eframe::egui::{self, *};
use files::*;
use model::{Area, *};
use rfd::FileDialog;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

const ACCENT: Color32 = Color32::from_rgb(13, 122, 115);
const PROFILE: &str = "https://github.com/matteofrongillo";
fn color([r, g, b]: Color) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn texture(ctx: &Context, name: &str, img: image::RgbaImage) -> TextureHandle {
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img),
        TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
    )
}
fn main() -> eframe::Result {
    let icon = svg(include_bytes!("../assets/tabutex.svg"), 128).unwrap();
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1310., 820.])
            .with_min_inner_size([900., 620.])
            .with_icon(IconData {
                rgba: icon.into_raw(),
                width: 128,
                height: 128,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "TabuTeX",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
#[derive(PartialEq, Clone, Copy)]
enum Action {
    New,
    Open,
    Recent(usize),
    Close,
}
#[derive(Clone, Copy)]
enum Drag {
    Edge(Edge),
    Select,
    Header(bool),
    Move(u64, usize, bool),
}
struct App {
    t: Table,
    saved: Table,
    prefs: Prefs,
    path: Option<PathBuf>,
    undo: Vec<Table>,
    redo: Vec<Table>,
    history: bool,
    dragging: bool,
    start: Pos,
    end: Pos,
    block: usize,
    edge: Option<Edge>,
    whole: bool,
    brush: Line,
    tool: usize,
    tab: usize,
    drag: Option<Drag>,
    context_at: Option<Pos2>,
    header_axis: Option<bool>,
    math: math::Cache,
    zoom: f32,
    inline: bool,
    focus: bool,
    reveal_cell: bool,
    images: HashMap<PathBuf, Option<TextureHandle>>,
    github: TextureHandle,
    logo: TextureHandle,
    status: String,
    error: String,
    source: bool,
    props: bool,
    settings: Option<usize>,
    startup: bool,
    new_dialog: bool,
    options: [usize; 4],
    new_width: f32,
    new_align: usize,
    split: [usize; 2],
    search: bool,
    query: String,
    replacement: String,
    code_search: bool,
    hit: Option<usize>,
    find_next: bool,
    clip: Option<(String, Vec<Vec<Cell>>)>,
    pending: Option<Action>,
    closing: bool,
    recovery: bool,
    autosaved: Instant,
    worker: Option<mpsc::Receiver<Result<String>>>,
    snapshot: Option<PathBuf>,
    frames: u32,
}
impl App {
    fn new(ctx: &Context) -> Self {
        let mut prefs: Prefs = if cfg!(test) {
            Prefs::default()
        } else {
            std::fs::read(config("preferences.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        };
        prefs.theme = prefs.theme.min(2);
        prefs.indent = prefs.indent.min(8);
        prefs.zoom = prefs.zoom.clamp(0.3, 3.);
        ctx.set_theme(
            [
                ThemePreference::Light,
                ThemePreference::Dark,
                ThemePreference::System,
            ][prefs.theme],
        );
        // The document and application use separate font families.
        let mut fonts = FontDefinitions::default();
        for (name, data) in [
            (
                "CMU Roman",
                include_bytes!("../assets/cmu/cmunrm.otf").as_slice(),
            ),
            (
                "CMU Bold",
                include_bytes!("../assets/cmu/cmunbx.otf").as_slice(),
            ),
            (
                "CMU Italic",
                include_bytes!("../assets/cmu/cmunti.otf").as_slice(),
            ),
            (
                "CMU Bold Italic",
                include_bytes!("../assets/cmu/cmunbi.otf").as_slice(),
            ),
        ] {
            let mut family = fonts.families[&FontFamily::Proportional].clone();
            family.insert(0, name.into());
            fonts
                .font_data
                .insert(name.into(), FontData::from_static(data).into());
            fonts.families.insert(FontFamily::Name(name.into()), family);
        }
        fonts.font_data.insert(
            "Noto Sans".into(),
            FontData::from_static(include_bytes!("../assets/NotoSans-Regular.ttf")).into(),
        );
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "Noto Sans".into());
        ctx.set_fonts(fonts);
        ctx.options_mut(|o| o.input_options.zoom_modifier = Modifiers::CTRL);
        ctx.all_styles_mut(|s| {
            s.interaction.resize_grab_radius_side = 5.;
            s.spacing.item_spacing = vec2(8., 6.);
            s.spacing.button_padding = vec2(9., 5.);
            s.spacing.interact_size.y = 26.;
            s.visuals.selection.bg_fill = ACCENT;
            s.visuals.selection.stroke = Stroke::new(1., Color32::WHITE);
        });
        let t = Table::new(4, 3, 0, 2);
        let mut a = Self {
            saved: t.clone(),
            t,
            zoom: prefs.zoom,
            prefs,
            path: None,
            undo: vec![],
            redo: vec![],
            history: false,
            dragging: false,
            start: (0, 0),
            end: (0, 0),
            block: 0,
            edge: None,
            whole: false,
            brush: Line::new(1),
            tool: 0,
            tab: 0,
            drag: None,
            context_at: None,
            header_axis: None,
            math: math::Cache::default(),
            inline: false,
            focus: false,
            reveal_cell: false,
            images: HashMap::new(),
            github: texture(
                ctx,
                "github",
                svg(include_bytes!("../assets/github.svg"), 48).unwrap(),
            ),
            logo: texture(
                ctx,
                "logo",
                svg(include_bytes!("../assets/tabutex.svg"), 64).unwrap(),
            ),
            status: "Double-click to edit   ·   Right-click for actions".into(),
            error: String::new(),
            source: true,
            props: true,
            settings: None,
            startup: true,
            new_dialog: false,
            options: [4, 3, 0, 2],
            new_width: 150.,
            new_align: 1,
            split: [2, 2],
            search: false,
            query: String::new(),
            replacement: String::new(),
            code_search: false,
            hit: None,
            find_next: false,
            clip: None,
            pending: None,
            closing: false,
            recovery: !cfg!(test) && config("recovery.json").is_file(),
            autosaved: Instant::now(),
            worker: None,
            snapshot: std::env::var_os("TABUTEX_SCREENSHOT").map(PathBuf::from),
            frames: 0,
        };
        if !cfg!(test)
            && let Some(path) = std::env::args_os().nth(1)
        {
            a.load(PathBuf::from(path));
        }
        a
    }
    fn id(&self) -> u64 {
        self.t.id(self.start)
    }
    fn area(&self) -> Area {
        self.t.area(self.start, self.end)
    }
    fn select(&mut self, p: Pos) {
        self.start = p;
        self.end = p;
        self.block = 0;
        self.edge = None;
        self.header_axis = None;
        self.context_at = None;
        self.inline = false;
    }
    fn select_all_cells(&mut self) {
        self.select((0, 0));
        self.end = (self.t.rows.len() - 1, self.t.cols.len() - 1);
        self.drag = None;
        self.focus = false;
    }
    fn select_headers(&mut self, col: bool, anchor: usize, head: usize) {
        self.select(if col { (0, anchor) } else { (anchor, 0) });
        self.end = if col {
            (self.t.rows.len() - 1, head)
        } else {
            (head, self.t.cols.len() - 1)
        };
        self.header_axis = Some(col);
    }
    fn header_range(&self, col: bool) -> (usize, usize) {
        let (a, b) = if col {
            (self.start.1, self.end.1)
        } else {
            (self.start.0, self.end.0)
        };
        (a.min(b), a.max(b))
    }
    fn reset(&mut self) {
        self.select((0, 0));
        self.drag = None;
        self.images.clear();
        self.focus = false;
        self.hit = None;
        self.find_next = false;
        self.history = true;
    }
    fn report(&mut self, res: Result<String>) {
        match res {
            Ok(s) => self.status = s,
            Err(e) => self.error = format!("{e:#}"),
        }
    }
    fn remember(&mut self, path: PathBuf) {
        self.prefs.recent.retain(|p| p != &path);
        self.prefs.recent.insert(0, path.clone());
        self.prefs.recent.truncate(10);
        self.path = Some(path);
    }
    fn load(&mut self, path: PathBuf) {
        match read(&path) {
            Ok(t) => {
                self.install(t);
                self.remember(std::path::absolute(&path).unwrap_or(path));
            }
            Err(e) => self.error = format!("{e:#}"),
        }
    }
    fn install(&mut self, t: Table) {
        self.startup = false;
        self.new_dialog = false;
        self.reset();
        self.t = t;
        self.saved = self.t.clone();
        self.path = None;
        self.clear_recovery();
        self.undo.clear();
        self.redo.clear();
        self.status = "Ready".into();
    }
    fn write(&mut self, as_new: bool, collect: bool) -> Result<bool> {
        let dest = if as_new || self.path.is_none() {
            FileDialog::new()
                .add_filter("TabuTeX", &["tabutex"])
                .set_file_name("table.tabutex")
                .save_file()
                .map(|p| p.with_extension("tabutex"))
        } else {
            self.path.clone()
        };
        let Some(p) = dest else { return Ok(false) };
        let mut t = self.t.clone();
        let old = base(&self.path);
        let new = p.parent().context("Missing directory")?;
        relocate(&mut t, &old, new, collect)?;
        t.validate()?;
        write_json(&p, &t)?;
        if !collect {
            for entry in self.undo.iter_mut().chain(&mut self.redo) {
                relocate(entry, &old, new, false)?;
            }
            self.t = t;
            self.saved = self.t.clone();
            self.remember(p.clone());
            self.history = true;
            self.clear_recovery();
        }
        self.status = format!("Saved {}", p.display());
        Ok(true)
    }
    fn save(&mut self, as_new: bool, collect: bool) -> bool {
        match self.write(as_new, collect) {
            Ok(b) => b,
            Err(e) => {
                self.error = format!("{e:#}");
                false
            }
        }
    }
    fn clear_recovery(&self) {
        if !cfg!(test) && !self.recovery {
            let _ = std::fs::remove_file(config("recovery.json"));
        }
    }
    fn request(&mut self, ctx: &Context, a: Action) {
        if self.t != self.saved {
            self.pending = Some(a)
        } else {
            self.act(ctx, a)
        }
    }
    fn act(&mut self, ctx: &Context, a: Action) {
        match a {
            Action::New => self.new_dialog = true,
            Action::Open => {
                if let Some(p) = FileDialog::new()
                    .add_filter("TabuTeX", &["tabutex"])
                    .pick_file()
                {
                    self.load(p)
                }
            }
            Action::Recent(i) => self.load(self.prefs.recent[i].clone()),
            Action::Close => {
                self.clear_recovery();
                self.closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        }
    }
    fn src(&self) -> latex::Source {
        latex::generate(&self.t, self.prefs.indent, &base(&self.path))
    }
    fn output(&mut self, ext: &str, full: bool) {
        if self.worker.is_some() {
            return;
        }
        let Some(path) = FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!("table.{ext}"))
            .save_file()
            .map(|p| p.with_extension(ext))
        else {
            return;
        };
        let mut t = self.t.clone();
        let root = base(&self.path);
        if ext == "tex" {
            let dir = path.parent().unwrap();
            let res = relocate(&mut t, &root, dir, false).and_then(|_| {
                let s = latex::generate(&t, self.prefs.indent, dir);
                let data = if full { s.document() } else { s.code };
                atomic(&path, data.as_bytes())?;
                Ok(format!("Saved {}", path.display()))
            });
            self.report(res);
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        self.status = format!("Exporting {ext}…");
        let dpi = self.prefs.dpi;
        std::thread::spawn(move || {
            let _ = tx.send(export(t, root, path, dpi));
        });
    }
    fn undo(&mut self, forward: bool) {
        let (from, to) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(t) = from.pop() {
            to.push(std::mem::replace(&mut self.t, t));
            self.reset();
        }
    }
    fn copy(&mut self, ctx: &Context, cut: bool) {
        let Area(r, c, x, y) = self.area();
        let mut clip = vec![];
        let mut lines = vec![];
        for i in r..=x {
            let mut row = vec![];
            let mut values = vec![];
            for j in c..=y {
                let cell = &self.t.cells[&self.t.grid[i][j]];
                row.push(cell.clone());
                values.push(
                    cell.blocks
                        .iter()
                        .map(|b| b.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            clip.push(row);
            lines.push(values.join("\t"))
        }
        if cut {
            self.block = 0;
            for i in r..=x {
                for j in c..=y {
                    self.t.cells.insert(self.t.grid[i][j], Cell::default());
                }
            }
        }
        let s = lines.join("\n");
        self.clip = Some((s.clone(), clip));
        ctx.copy_text(s);
    }
    fn paste(&mut self, s: &str) {
        let (r, c) = self.start;
        let clip = if let Some((text, cells)) = &self.clip
            && text == s
        {
            cells.clone()
        } else {
            s.lines()
                .map(|l| {
                    l.split('\t')
                        .map(|v| {
                            let mut cell = Cell::default();
                            cell.blocks[0].text = v.into();
                            cell
                        })
                        .collect()
                })
                .collect()
        };
        let mut visited = std::collections::HashSet::new();
        for (i, row) in clip.into_iter().enumerate() {
            for (j, cell) in row.into_iter().enumerate() {
                if let Some(&id) = self.t.grid.get(r + i).and_then(|v| v.get(c + j))
                    && visited.insert(id)
                {
                    self.t.cells.insert(id, cell);
                }
            }
        }
        self.block = 0;
    }
    fn insert(&mut self, k: usize) {
        let mut b = Block::new(k);
        if k == 1 {
            let Some(path) = FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "pdf"])
                .pick_file()
            else {
                return;
            };
            b.text = pathdiff::diff_paths(&path, base(&self.path))
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned();
        }
        let id = self.id();
        let blocks = &mut self.t.cells.get_mut(&id).unwrap().blocks;
        if blocks.len() == 1 && blocks[0].text.is_empty() {
            blocks.clear()
        }
        self.block = blocks.len();
        blocks.push(b);
        self.props = true;
        self.inline = false;
    }
    // Consume Tab before egui assigns keyboard focus to the next toolbar control.
    fn grid_keys(&mut self, ctx: &Context, input: &mut RawInput) {
        if self.startup
            || self.recovery
            || self.new_dialog
            || self.pending.is_some()
            || self.settings.is_some()
            || self.context_at.is_some()
            || !self.error.is_empty()
            || Popup::is_any_open(ctx)
        {
            return;
        }
        let focused = ctx.memory(|m| m.focused());
        let properties = focused == Some(Id::new(("text", self.id(), self.block)));
        if focused.is_some() && !properties && !self.inline {
            return;
        }
        input.events.retain(|event| {
            let Event::Key {
                key: Key::Tab,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if modifiers.ctrl || modifiers.command || modifiers.alt {
                return true;
            }
            let spans = self.t.spans();
            let current = spans[&self.id()];
            let mut anchors: Vec<_> = spans.values().map(|a| (a.0, a.1)).collect();
            anchors.sort_unstable();
            let index = anchors.binary_search(&(current.0, current.1)).unwrap();
            let next = if modifiers.shift {
                index.saturating_sub(1)
            } else {
                (index + 1).min(anchors.len() - 1)
            };
            if index != next {
                let editing = self.inline;
                self.select(anchors[next]);
                self.inline = editing;
                self.focus = editing;
                self.reveal_cell = true;
                if properties {
                    ctx.memory_mut(|m| m.request_focus(Id::new(("text", self.id(), self.block))));
                }
            }
            false
        });
    }
    fn shortcuts(&mut self, ctx: &Context) {
        let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        if key(Key::S) {
            self.save(false, false);
        }
        if key(Key::O) {
            self.request(ctx, Action::Open)
        }
        if key(Key::N) {
            self.request(ctx, Action::New)
        }
        if key(Key::F) {
            self.search = true
        }
        if self.context_at.is_some()
            || self.recovery
            || !self.error.is_empty()
            || ctx.wants_keyboard_input()
            || self.new_dialog
            || self.pending.is_some()
        {
            return;
        }
        if key(Key::Z) {
            self.undo(false)
        }
        if key(Key::Y) {
            self.undo(true)
        }
        if key(Key::A) {
            self.select_all_cells();
        }
        for e in ctx.input(|i| i.events.clone()) {
            match e {
                Event::Copy => self.copy(ctx, false),
                Event::Cut => self.copy(ctx, true),
                Event::Paste(s) => self.paste(&s),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command => {
                    let (r, c) = self.start;
                    match key {
                        Key::ArrowLeft => self.select((r, c.saturating_sub(1))),
                        Key::ArrowRight => self.select((r, (c + 1).min(self.t.cols.len() - 1))),
                        Key::ArrowUp => self.select((r.saturating_sub(1), c)),
                        Key::ArrowDown => self.select(((r + 1).min(self.t.rows.len() - 1), c)),
                        Key::Enter | Key::F2 => {
                            self.inline = true;
                            self.focus = true
                        }
                        Key::Delete => {
                            let a = self.area();
                            for (id, q) in self.t.spans() {
                                if a.contains((q.0, q.1)) {
                                    self.t.cells.get_mut(&id).unwrap().blocks = vec![Block::new(0)]
                                }
                            }
                            self.block = 0
                        }
                        _ => (),
                    }
                }
                _ => (),
            }
        }
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        self.grid_keys(ctx, raw);
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.frame(ctx);
    }
}
impl App {
    fn frame(&mut self, ctx: &Context) {
        let before = self.t.clone();
        let old = self.prefs.clone();
        self.history = false;
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            if self.worker.is_some() || self.t != self.saved {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if self.worker.is_none() {
                    self.pending = Some(Action::Close)
                } else {
                    self.error = "Wait for export to finish.".into()
                }
            } else {
                self.clear_recovery();
            }
        }
        if let Some(rx) = &self.worker {
            ctx.request_repaint_after(Duration::from_millis(100));
            match rx.try_recv() {
                Ok(res) => {
                    self.worker = None;
                    self.report(res)
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker = None;
                    self.error = "Export stopped".into()
                }
                _ => (),
            }
        }
        if self.startup {
            CentralPanel::default().show(ctx, |_| {});
            if !self.recovery
                && self.error.is_empty()
                && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O))
            {
                self.act(ctx, Action::Open);
            }
        } else {
            self.shortcuts(ctx);
            self.menu(ctx);
            self.ribbon(ctx);
            self.status_bar(ctx);
            if self.source {
                self.source_panel(ctx)
            }
            if self.props {
                self.inspector(ctx)
            }
            self.canvas(ctx);
        }
        self.dialogs(ctx);
        if !self.history && self.t != before {
            if !self.dragging {
                self.undo.push(before);
                if self.undo.len() > (100000 / self.t.cells.len()).clamp(2, 100) {
                    self.undo.remove(0);
                }
            }
            self.redo.clear();
            self.dragging = ctx.input(|i| i.pointer.primary_down());
            ctx.request_repaint();
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            self.dragging = false
        }
        if self.prefs != old && !cfg!(test) {
            ctx.set_theme(
                [
                    ThemePreference::Light,
                    ThemePreference::Dark,
                    ThemePreference::System,
                ][self.prefs.theme],
            );
            if let Err(e) = write_json(&config("preferences.json"), &self.prefs) {
                self.error = e.to_string()
            }
        }
        if !cfg!(test) && self.prefs.autosave && !self.recovery && self.t != self.saved {
            ctx.request_repaint_after(Duration::from_secs(2));
            if self.autosaved.elapsed() > Duration::from_secs(15) {
                if let Err(e) = write_json(&config("recovery.json"), &(&self.path, &self.t)) {
                    self.error = e.to_string()
                }
                self.autosaved = Instant::now();
            }
        }
        if let Some(path) = &self.snapshot {
            self.frames += 1;
            if self.frames == 5 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            ctx.request_repaint();
            if let Some(img) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let _ = image::save_buffer(
                    path,
                    img.as_raw(),
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
                ctx.send_viewport_cmd(ViewportCommand::Close);
                self.snapshot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests;
