use super::*;

fn divider_grip(ctx: &Context, panel: &Response, vertical: bool) {
    let (center, size) = if vertical {
        (panel.rect.left_center() + vec2(2., 0.), vec2(4., 38.))
    } else {
        (panel.rect.center_top() + vec2(0., 2.), vec2(38., 4.))
    };
    let grip = Rect::from_center_size(center, size);
    let color = if ctx
        .pointer_hover_pos()
        .is_some_and(|p| grip.expand(5.).contains(p))
    {
        ACCENT
    } else {
        ctx.style().visuals.widgets.noninteractive.bg_stroke.color
    };
    ctx.layer_painter(panel.layer_id)
        .rect_filled(grip, 2., color);
}
fn combo(ui: &mut Ui, id: &str, value: &mut usize, items: &[&str]) {
    ComboBox::from_id_salt(id)
        .height(if items == ENVS {
            330.
        } else {
            ui.spacing().combo_height
        })
        .selected_text(items[*value])
        .show_ui(ui, |ui| {
            for (i, label) in items.iter().enumerate() {
                ui.selectable_value(value, i, *label);
            }
        });
}
fn mm(ui: &mut Ui, name: &str, v: &mut f32, min: f32) -> bool {
    ui.add(
        DragValue::new(v)
            .prefix(format!("{name} "))
            .suffix(" mm")
            .speed(0.15)
            .range(min..=1000.),
    )
    .changed()
}
fn colour_menu(ui: &mut Ui, value: &mut Color) {
    let trigger = ui
        .add(Button::new("").fill(color(*value)).min_size(vec2(28., 20.)))
        .on_hover_text("Choose colour");
    let id = trigger.id.with("spectrum");
    let mut spectrum = ui.data(|data| data.get_temp::<bool>(id).unwrap_or_default());
    if trigger.clicked() {
        spectrum = false;
    }
    Popup::menu(&trigger)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(238.);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut spectrum, false, "Colours");
                ui.selectable_value(&mut spectrum, true, "Spectrum");
            });
            ui.separator();
            if spectrum {
                ui.spacing_mut().slider_width = 238.;
                let mut picked = color(*value);
                if egui::color_picker::color_picker_color32(
                    ui,
                    &mut picked,
                    egui::color_picker::Alpha::Opaque,
                ) {
                    *value = picked.to_srgba_unmultiplied()[..3].try_into().unwrap();
                }
            } else {
                ui.spacing_mut().item_spacing = vec2(3., 3.);
                for row in include_str!("palette.txt").lines() {
                    ui.horizontal(|ui| {
                        for hex in row.split_whitespace() {
                            let rgb = u32::from_str_radix(hex, 16).unwrap();
                            let swatch = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
                            let mut button = Button::new("").fill(color(swatch)).corner_radius(2);
                            if *value == swatch {
                                button = button.stroke(Stroke::new(2., ACCENT));
                            }
                            if ui
                                .add_sized([21., 21.], button)
                                .on_hover_text(format!("#{hex}"))
                                .clicked()
                            {
                                *value = swatch;
                                ui.close();
                            }
                        }
                    });
                }
            }
            ui.data_mut(|data| data.insert_temp(id, spectrum));
        });
}
fn paint(ui: &mut Ui, name: &str, v: &mut Color) {
    if !name.is_empty() {
        ui.label(name);
    }
    colour_menu(ui, v);
    let id = ui.next_auto_id();
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| latex::hex(*v));
    let res = ui.add(
        TextEdit::singleline(&mut text)
            .desired_width(61.)
            .char_limit(7),
    );
    if res.has_focus() {
        let h = text.trim_start_matches('#');
        if h.len() == 6
            && let Ok(x) = u32::from_str_radix(h, 16)
        {
            *v = [(x >> 16) as u8, (x >> 8) as u8, x as u8]
        }
        ui.data_mut(|d| d.insert_temp(id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
}
fn button(ui: &mut Ui, title: &str) -> bool {
    if ui.button(title).clicked() {
        ui.close();
        true
    } else {
        false
    }
}
fn col(i: usize) -> String {
    if i >= 26 {
        format!("{}{}", col(i / 26 - 1), (65 + i % 26) as u8 as char)
    } else {
        ((65 + i) as u8 as char).to_string()
    }
}
pub fn address((r, c): Pos) -> String {
    format!("{}{}", col(c), r + 1)
}
impl App {
    fn exports(&mut self, ui: &mut Ui) {
        for (ext, title) in [
            ("tex", "LaTeX fragment"),
            ("tex", "Standalone document"),
            ("pdf", "PDF"),
            ("svg", "SVG"),
            ("png", "PNG"),
        ] {
            if button(ui, title) {
                self.output(ext, title.starts_with("Standalone"));
            }
        }
    }
    fn theme(&mut self, ui: &mut Ui) {
        combo(
            ui,
            "theme",
            &mut self.prefs.theme,
            &["Light", "Dark", "System"],
        )
    }
    pub fn menu(&mut self, ctx: &Context) {
        TopBottomPanel::top("menu").show(ctx, |ui| {
            MenuBar::new().ui(ui, |ui| {
                ui.image((self.logo.id(), vec2(23., 23.)));
                ui.strong("TabuTeX");
                ui.separator();
                ui.menu_button("File", |ui| {
                    ui.set_min_width(205.);
                    if command(ui, "New table", "Ctrl+N", true) {
                        self.request(ctx, Action::New)
                    }
                    if command(ui, "Open…", "Ctrl+O", true) {
                        self.request(ctx, Action::Open)
                    }
                    ui.menu_button("Recent", |ui| {
                        for i in 0..self.prefs.recent.len() {
                            if button(ui, &self.prefs.recent[i].display().to_string()) {
                                self.request(ctx, Action::Recent(i))
                            }
                        }
                    });
                    ui.separator();
                    if command(ui, "Save", "Ctrl+S", true) {
                        self.save(false, false);
                    }
                    if button(ui, "Save as…") {
                        self.save(true, false);
                    }
                    if button(ui, "Collect project and assets…") {
                        self.save(true, true);
                    }
                    ui.menu_button("Export", |ui| self.exports(ui));
                    ui.separator();
                    if button(ui, "Quit") {
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    }
                });
                ui.menu_button("Edit", |ui| {
                    ui.set_min_width(175.);
                    if command(ui, "Undo", "Ctrl+Z", !self.undo.is_empty()) {
                        self.undo(false)
                    }
                    if command(ui, "Redo", "Ctrl+Y", !self.redo.is_empty()) {
                        self.undo(true)
                    }
                    ui.separator();
                    self.clipboard_menu(ui);
                    ui.separator();
                    if command(ui, "Select all cells", "Ctrl+A", true) {
                        self.select_all_cells();
                    }
                });
                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut self.source, "LaTeX pane");
                    ui.checkbox(&mut self.props, "Properties");
                    ui.checkbox(&mut self.prefs.guides, "Border guides");
                    if button(ui, "Reset zoom") {
                        self.zoom = 1.;
                    }
                });
                ui.menu_button("Insert", |ui| self.insert_menu(ui));
                ui.menu_button("Table", |ui| {
                    ui.set_min_width(166.);
                    self.structure_menu(ui);
                    ui.separator();
                    for (tab, name) in [
                        (1, "Borders"),
                        (2, "Row and column layout"),
                        (4, "Table properties"),
                    ] {
                        if button(ui, name) {
                            self.tab = tab;
                        }
                    }
                });
                ui.menu_button("Search", |ui| {
                    ui.set_min_width(185.);
                    if command(ui, "Find and replace", "Ctrl+F", true) {
                        self.search = true;
                        self.code_search = false
                    }
                    if button(ui, "Find in source") {
                        self.search = true;
                        self.code_search = true;
                        self.source = true
                    }
                });
                ui.menu_button("Settings", |ui| {
                    for (i, v) in [
                        "Appearance",
                        "Editor preferences",
                        "LaTeX preferences",
                        "Export preferences",
                    ]
                    .iter()
                    .enumerate()
                    {
                        if button(ui, v) {
                            self.settings = Some(i)
                        }
                    }
                    ui.separator();
                    let icon = egui::Image::new((self.github.id(), vec2(19., 20.)))
                        .tint(ui.visuals().text_color());
                    if ui
                        .add(Button::image_and_text(icon, "GitHub  ↗  matteofrongillo"))
                        .on_hover_text(PROFILE)
                        .clicked()
                    {
                        ctx.open_url(OpenUrl::new_tab(PROFILE));
                        ui.close();
                    }
                    if button(ui, "About TabuTeX") {
                        self.settings = Some(4)
                    }
                });
                ui.menu_button("Help", |ui| {
                    if button(ui, "Editing and shortcuts") {
                        self.settings = Some(5)
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.theme(ui);
                    ui.separator();
                    let name = self
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|p| p.to_string_lossy())
                        .unwrap_or("Untitled".into());
                    let display = format!("{name}{}", if self.t != self.saved { " *" } else { "" });
                    ui.add(Label::new(RichText::new(&display).weak()).truncate())
                        .on_hover_text(display);
                });
            });
        });
    }
    pub fn ribbon(&mut self, ctx: &Context) {
        TopBottomPanel::top("ribbon").show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, label) in ["Home", "Borders", "Layout", "Insert", "Table", "LaTeX"]
                    .iter()
                    .enumerate()
                {
                    let active = self.tab == i;
                    let tab = ui.add(
                        Button::new(if active {
                            RichText::new(*label).strong()
                        } else {
                            RichText::new(*label)
                        })
                        .frame_when_inactive(false),
                    );
                    if tab.clicked() {
                        self.tab = i;
                    }
                    if active {
                        ui.painter().hline(
                            tab.rect.x_range(),
                            tab.rect.bottom(),
                            Stroke::new(2.5, ACCENT),
                        );
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(!self.undo.is_empty(), Button::new("Undo"))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    self.undo(false)
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                    .on_hover_text("Ctrl+Y")
                    .clicked()
                {
                    self.undo(true)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.menu_button("Export", |ui| self.exports(ui));
                    if ui
                        .add(Button::new(RichText::new("Save").color(Color32::WHITE)).fill(ACCENT))
                        .on_hover_text("Ctrl+S")
                        .clicked()
                    {
                        self.save(false, false);
                    }
                    if ui
                        .button("+ New")
                        .on_hover_text("New table  Ctrl+N")
                        .clicked()
                    {
                        self.request(ctx, Action::New)
                    }
                });
            });
            ui.separator();
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                ui.spacing_mut().button_padding.x = 7.;
                ui.horizontal_wrapped(|ui| match self.tab {
                    0 => {
                        combo(ui, "env", &mut self.t.env, &ENVS);
                        self.styles(ui);
                        ui.separator();
                        self.format(ui);
                        ui.separator();
                        if ui.button("Merge").clicked() {
                            self.merge()
                        }
                        if ui.button("Split…").clicked() {
                            self.settings = Some(6)
                        }
                        if ui.button("+ Row").clicked() {
                            self.axis(false, 5)
                        }
                        if ui.button("+ Column").clicked() {
                            self.axis(true, 5)
                        }
                    }
                    1 => {
                        self.styles(ui);
                        ui.separator();
                        for (i, s) in ["Select", "Draw", "Erase", "Pick style"].iter().enumerate() {
                            ui.selectable_value(&mut self.tool, i, *s);
                        }
                        ui.separator();
                        let old = self.brush;
                        self.rule_type(ui);
                        self.rule_width(ui);
                        paint(ui, "Ink", &mut self.brush.color);
                        ui.checkbox(&mut self.whole, "Full line");
                        if self.brush.kind == 5 {
                            mm(ui, "Left trim", &mut self.brush.trim[0], 0.);
                            mm(ui, "Right trim", &mut self.brush.trim[1], 0.);
                        }
                        let apply = ui.button("Apply").clicked();
                        if (apply || old != self.brush)
                            && let Some(e) = self.edge
                        {
                            self.apply_edge(e, self.brush)
                        }
                        ui.menu_button("Apply to", |ui| {
                            for (i, k) in [
                                "All", "Outside", "Inside", "Top", "Bottom", "Left", "Right",
                                "Clear",
                            ]
                            .iter()
                            .enumerate()
                            {
                                if button(ui, k) {
                                    self.borders(i)
                                }
                            }
                        });
                    }
                    2 => {
                        for (col, title) in [(false, "Rows"), (true, "Columns")] {
                            ui.menu_button(title, |ui| {
                                for (i, k) in [
                                    "Insert before",
                                    "Duplicate",
                                    "Delete",
                                    "Move earlier",
                                    "Move later",
                                    "Insert after",
                                    "Distribute evenly",
                                ]
                                .iter()
                                .enumerate()
                                {
                                    if button(ui, k) {
                                        self.axis(col, i)
                                    }
                                }
                            });
                        }
                        if ui.button("Merge").clicked() {
                            self.merge()
                        }
                        if ui.button("Split…").clicked() {
                            self.settings = Some(6)
                        }
                        if ui.button("Unmerge").clicked() {
                            self.t.unmerge(self.start);
                            self.select(self.start)
                        }
                        let (r, c) = self.start;
                        if mm(ui, "Width", &mut self.t.cols[c], 1.) {
                            self.t.width = self.t.base_width();
                        }
                        mm(ui, "Height", &mut self.t.rows[r].height, 1.);
                        mm(ui, "Above", &mut self.t.rows[r].above, 0.);
                        mm(ui, "Below", &mut self.t.rows[r].below, 0.);
                    }
                    3 => {
                        ui.label("Add block");
                        for (i, k) in KINDS.iter().enumerate() {
                            if ui.button(*k).clicked() {
                                self.insert(i)
                            }
                        }
                    }
                    4 => {
                        combo(ui, "env2", &mut self.t.env, &ENVS);
                        let mut w = self.t.width;
                        if mm(ui, "Width", &mut w, 5.) {
                            self.t.resize(w)
                        }
                        combo(ui, "align", &mut self.t.align, &["Left", "Centre", "Right"]);
                        ui.label("Caption");
                        ui.add(TextEdit::singleline(&mut self.t.caption).desired_width(165.));
                        ui.label("Label");
                        ui.add(TextEdit::singleline(&mut self.t.label).desired_width(115.));
                        self.t
                            .label
                            .retain(|c| c.is_ascii_alphanumeric() || ":_-.".contains(c));
                        if matches!(self.t.env, 4 | 7) {
                            let n = self.t.rows.len();
                            ui.add(
                                DragValue::new(&mut self.t.header)
                                    .range(0..=n - self.t.footer)
                                    .prefix("Header rows "),
                            );
                            ui.add(
                                DragValue::new(&mut self.t.footer)
                                    .range(0..=n - self.t.header)
                                    .prefix("Footer rows "),
                            );
                        } else {
                            ui.label("In-text placement").on_hover_text("H: exactly here · h: here if possible · t: top · b: bottom · p: float page · !: relax limits");
                            let current = self.t.float_placement().unwrap_or("");
                            let mut selected = current;
                            ComboBox::from_id_salt("placement")
                                .selected_text(if current.is_empty() { "No float" } else { current })
                                .show_ui(ui, |ui| {
                                    for value in self.t.placement_options() {
                                        ui.selectable_value(&mut selected, value, if value.is_empty() { "No float" } else { value });
                                    }
                                });
                            if current != selected {
                                let value = selected.to_owned();
                                self.t.set_placement(&value);
                            }
                        }
                    }
                    _ => {
                        ui.checkbox(&mut self.source, "Live source");
                        ui.checkbox(&mut self.prefs.numbers, "Line numbers");
                        ui.add(
                            DragValue::new(&mut self.prefs.indent)
                                .range(0..=8)
                                .prefix("Indent "),
                        );
                        if ui.button("Copy table").clicked() {
                            ctx.copy_text(self.src().code)
                        }
                        if ui.button("Copy packages").clicked() {
                            ctx.copy_text(self.src().packages)
                        }
                        if ui.button("Copy document").clicked() {
                            ctx.copy_text(self.src().document())
                        }
                        if ui.button("Save .tex").clicked() {
                            self.output("tex", false)
                        }
                    }
                });
            });
            if self.tab != 1 {
                self.tool = 0;
            }
            if self.search {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Find");
                    if ui
                        .add(TextEdit::singleline(&mut self.query).desired_width(140.))
                        .changed()
                    {
                        self.hit = None
                    }
                    ui.checkbox(&mut self.code_search, "Source");
                    if ui.button("Next").clicked() && !self.query.is_empty() {
                        if self.code_search {
                            self.source = true;
                            self.find_next = true
                        } else {
                            self.find()
                        }
                    }
                    if !self.code_search {
                        ui.label("Replace");
                        ui.add(TextEdit::singleline(&mut self.replacement).desired_width(120.));
                        if ui.button("Replace all").clicked() && !self.query.is_empty() {
                            for b in self.t.cells.values_mut().flat_map(|c| &mut c.blocks) {
                                if b.kind != 1 {
                                    b.text = b.text.replace(&self.query, &self.replacement)
                                }
                            }
                        }
                    }
                    if ui.button("×").clicked() {
                        self.search = false;
                        self.hit = None;
                    }
                });
            }
            ui.add_space(4.);
        });
    }
    fn find(&mut self) {
        let mut all = vec![];
        for (id, a) in self.t.spans() {
            for (i, b) in self.t.cells[&id].blocks.iter().enumerate() {
                if b.text.contains(&self.query) {
                    all.push(((a.0, a.1), i));
                }
            }
        }
        all.sort();
        if let Some(&(p, i)) = all
            .iter()
            .find(|&&v| v > (self.start, self.block))
            .or(all.first())
        {
            self.select(p);
            self.block = i;
            self.status = format!("{} matching blocks", all.len())
        } else {
            self.status = "No matches".into()
        }
    }
    fn styles(&mut self, ui: &mut Ui) {
        ui.menu_button("Presets", |ui| {
            for (i, s) in STYLES.iter().enumerate() {
                if button(ui, s) {
                    self.t.style(i)
                }
            }
        });
    }
    fn merge(&mut self) {
        let a = self.area();
        self.t.merge(a);
        self.select((a.0, a.1));
    }
    fn axis(&mut self, col: bool, action: usize) {
        let i = if col { self.start.1 } else { self.start.0 };
        let a = self.area();
        if action == 6 {
            if col {
                let range = if a.1 == a.3 {
                    0..self.t.cols.len()
                } else {
                    a.1..a.3 + 1
                };
                let v = &mut self.t.cols[range];
                let avg = v.iter().sum::<f32>() / v.len() as f32;
                v.fill(avg)
            } else {
                let range = if a.0 == a.2 {
                    0..self.t.rows.len()
                } else {
                    a.0..a.2 + 1
                };
                let v = &mut self.t.rows[range];
                let avg = v.iter().map(|r| r.height).sum::<f32>() / v.len() as f32;
                for r in v {
                    r.height = avg
                }
            }
            return;
        }
        if self.header_axis == Some(col) {
            let (a, b) = self.header_range(col);
            match self.t.axis_range(col, a, b, action) {
                Ok(()) => {
                    if col {
                        self.t.resize(self.t.width)
                    }
                    let n = if col {
                        self.t.cols.len()
                    } else {
                        self.t.rows.len()
                    };
                    let at = match action {
                        1 | 5 => b + 1,
                        2 => a.min(n - 1),
                        3 => a - 1,
                        4 => a + 1,
                        _ => a,
                    };
                    self.select_headers(col, at, if action == 2 { at } else { at + b - a });
                }
                Err(e) => {
                    self.context_at = None;
                    self.error = e.to_string()
                }
            }
            return;
        }
        let (idx, op) = if action == 5 { (i + 1, 0) } else { (i, action) };
        match self.t.axis(col, idx, op) {
            Ok(()) => {
                let mut p = self.start;
                let j = match action {
                    1 | 4 | 5 => i + 1,
                    3 => i.saturating_sub(1),
                    _ => i,
                };
                if col {
                    p.1 = j.min(self.t.cols.len() - 1);
                    self.t.resize(self.t.width)
                } else {
                    p.0 = j.min(self.t.rows.len() - 1)
                }
                self.select(p)
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    pub fn apply_edge(&mut self, e: Edge, l: Line) {
        let Edge(h, r, c) = e;
        if self.whole {
            if h {
                self.t.h[r].fill(l)
            } else {
                for row in &mut self.t.v {
                    row[c] = l
                }
            }
        } else {
            self.t.set(e, l)
        }
    }
    fn borders(&mut self, k: usize) {
        let a = self.area();
        for h in [true, false] {
            for r in a.0..=a.2 + usize::from(h) {
                for c in a.1..=a.3 + usize::from(!h) {
                    let side = if h {
                        if r == a.0 {
                            3
                        } else if r > a.2 {
                            4
                        } else {
                            2
                        }
                    } else if c == a.1 {
                        5
                    } else if c > a.3 {
                        6
                    } else {
                        2
                    };
                    if k == 0 || k == 7 || k == side || (k == 1 && side > 2) {
                        self.t.set(
                            Edge(h, r, c),
                            if k == 7 { Line::new(0) } else { self.brush },
                        )
                    }
                }
            }
        }
    }
    fn format(&mut self, ui: &mut Ui) {
        let id = self.id();
        let b = &self.t.cells[&id].blocks[self.block];
        let mut v = b.clone();
        ui.toggle_value(&mut v.bold, RichText::new("B").strong());
        ui.toggle_value(&mut v.italic, RichText::new("I").italics());
        ui.toggle_value(&mut v.underline, RichText::new("U").underline());
        ui.add(
            DragValue::new(&mut v.font)
                .range(4.0..=96.)
                .speed(0.5)
                .suffix(" pt"),
        );
        colour_menu(ui, &mut v.color);
        combo(
            ui,
            "textalign",
            &mut v.align,
            &[
                "Top left",
                "Top centre",
                "Top right",
                "Middle left",
                "Centre",
                "Middle right",
                "Bottom left",
                "Bottom centre",
                "Bottom right",
            ],
        );
        if v != *b {
            let old = b.clone();
            let area = self.area();
            for (id, q) in self.t.spans() {
                if area.contains((q.0, q.1)) {
                    let blocks = &mut self.t.cells.get_mut(&id).unwrap().blocks;
                    for (i, b) in blocks.iter_mut().enumerate() {
                        if self.start == self.end && i != self.block {
                            continue;
                        }
                        if old.bold != v.bold {
                            b.bold = v.bold
                        }
                        if old.italic != v.italic {
                            b.italic = v.italic
                        }
                        if old.underline != v.underline {
                            b.underline = v.underline
                        }
                        if old.color != v.color {
                            b.color = v.color
                        }
                        if old.font != v.font {
                            b.font = v.font
                        }
                        if old.align != v.align {
                            b.align = v.align
                        }
                    }
                }
            }
        }
    }
    pub fn inspector(&mut self, ctx: &Context) {
        let max_height = (ctx.available_rect().height() - 160.).max(105.);
        let panel = TopBottomPanel::bottom("props")
            .resizable(true)
            .default_height(186.)
            .height_range(105.0..=max_height)
            .show(ctx, |ui| {
                // Reserve the scrollbar gutter even when everything fits.
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
                let id = self.id();
                let a = self.area();
                ScrollArea::vertical()
                    .id_salt("prop_scroll")
                    .auto_shrink([false, false])
                    .min_scrolled_height(0.)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(format!("Cell {}", address(self.start)));
                            let len = self.t.cells[&id].blocks.len();
                            ComboBox::from_id_salt("blocks")
                                .selected_text(format!(
                                    "{} · {}",
                                    self.block + 1,
                                    KINDS[self.t.cells[&id].blocks[self.block].kind]
                                ))
                                .show_ui(ui, |ui| {
                                    for (i, b) in self.t.cells[&id].blocks.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut self.block,
                                            i,
                                            format!("{} · {}", i + 1, KINDS[b.kind]),
                                        );
                                    }
                                });
                            ui.menu_button("+ Add", |ui| {
                                for (i, k) in KINDS.iter().enumerate() {
                                    if button(ui, k) {
                                        self.insert(i)
                                    }
                                }
                            });
                            let cell = self.t.cells.get_mut(&id).unwrap();
                            if ui.button("Remove").clicked() {
                                if cell.blocks.len() > 1 {
                                    cell.blocks.remove(self.block);
                                    self.block = self.block.saturating_sub(1)
                                } else {
                                    cell.blocks[0] = Block::new(0)
                                }
                            }
                            if len > 1 && ui.button("Move up").clicked() && self.block > 0 {
                                cell.blocks.swap(self.block, self.block - 1);
                                self.block -= 1;
                            }
                            ui.separator();
                            ui.weak("Drag the handle to move  ·  0 = auto size");
                        });
                        let cell = self.t.cells.get_mut(&id).unwrap();
                        let b = &mut cell.blocks[self.block];
                        ui.horizontal(|ui| {
                            let width = (ui.available_width() * 0.42).max(160.);
                            let hint = match b.kind {
                                1 => "Image path",
                                2 | 3 => r"LaTeX math, e.g. a\cdot b",
                                4 | 5 => "One item per line, two spaces per nesting level",
                                6 => "Raw LaTeX",
                                _ => "Text with inline math, e.g. Temperature $T = 25$.",
                            };
                            ScrollArea::vertical()
                                .id_salt("content")
                                .max_height(76.)
                                .show(ui, |ui| {
                                    ui.set_width(width);
                                    ui.add(
                                        TextEdit::multiline(&mut b.text)
                                            .id(Id::new(("text", id, self.block)))
                                            .desired_width(width)
                                            .desired_rows(4)
                                            .hint_text(hint),
                                    );
                                });
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    mm(ui, "W", &mut b.size[0], 0.);
                                    mm(ui, "H", &mut b.size[1], 0.);
                                    if b.kind == 1 {
                                        ui.checkbox(&mut b.lock, "Lock ratio");
                                    }
                                    if b.kind == 5 {
                                        combo(
                                            ui,
                                            "number",
                                            &mut b.numbering,
                                            &["1. 2.", "a) b)", "i. ii."],
                                        )
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    mm(ui, "X", &mut b.offset[0], -1000.);
                                    mm(ui, "Y", &mut b.offset[1], -1000.);
                                    mm(ui, "Indent", &mut b.indent, 0.);
                                });
                            });
                        });
                        ui.separator();
                        let old = (cell.bg, cell.pad);
                        let mut next = old;
                        ui.horizontal_wrapped(|ui| {
                            paint(ui, "Fill", &mut next.0);
                            ui.separator();
                            ui.label("Padding");
                            for (i, v) in ["T", "B", "L", "R"].iter().enumerate() {
                                mm(ui, v, &mut next.1[i], 0.);
                            }
                        });
                        if next != old {
                            for (id, q) in self.t.spans() {
                                if a.contains((q.0, q.1)) {
                                    let cell = self.t.cells.get_mut(&id).unwrap();
                                    if next.0 != old.0 {
                                        cell.bg = next.0
                                    }
                                    for i in 0..4 {
                                        if old.1[i] != next.1[i] {
                                            cell.pad[i] = next.1[i]
                                        }
                                    }
                                }
                            }
                        }
                    });
            });
        divider_grip(ctx, &panel.response, false);
    }
    pub fn status_bar(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.strong(format!("{} × {}", self.t.rows.len(), self.t.cols.len()));
                ui.separator();
                ui.label(address(self.start));
                if self.worker.is_some() {
                    ui.spinner();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom + 0.1).min(3.)
                    }
                    if ui.button(format!("{:.0}%", self.zoom * 100.)).clicked() {
                        self.zoom = 1.;
                    }
                    if ui.button("−").clicked() {
                        self.zoom = (self.zoom - 0.1).max(0.3)
                    }
                    ui.toggle_value(&mut self.source, "LaTeX");
                    ui.toggle_value(&mut self.props, "Properties");
                    ui.add(Label::new(&self.status).truncate());
                });
            });
        });
    }
    pub fn source_panel(&mut self, ctx: &Context) {
        let max_width = (ctx.available_rect().width() - 400.).max(280.);
        let panel = SidePanel::right("source")
            .resizable(true)
            .default_width(410.)
            .width_range(280.0..=max_width)
            .show(ctx, |ui| {
                ui.set_min_width(ui.available_width());
                let src = self.src();
                ui.add_space(5.);
                ui.horizontal_wrapped(|ui| {
                    ui.heading("LaTeX");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(RichText::new("Copy table").color(Color32::WHITE))
                                    .fill(ACCENT),
                            )
                            .clicked()
                        {
                            ctx.copy_text(src.code.clone());
                            self.status = "Copied table".into()
                        }
                        if ui.button(".tex").clicked() {
                            self.output("tex", false);
                        }
                    });
                });
                ui.separator();
                if src.convert && ui.button("Convert to tabularray").clicked() {
                    self.t.env = if self.t.env == 4 { 7 } else { 6 };
                }
                if !src.warnings.is_empty() {
                    ui.colored_label(Color32::from_rgb(207, 120, 39), &src.warnings[0])
                        .on_hover_text(src.warnings.join("\n"));
                }
                if self.find_next {
                    self.find_next = false;
                    let mut hits = src.code.match_indices(&self.query).map(|(i, _)| i);
                    self.hit = hits
                        .find(|&i| self.hit.is_none_or(|n| i > n))
                        .or_else(|| src.code.find(&self.query));
                    if self.hit.is_none() {
                        self.status = "No matches".into()
                    } else {
                        self.find_next = true
                    }
                }
                let mark = src.marks.get(&self.id());
                let follow = ui.data_mut(|d| {
                    let prev = d.get_temp::<u64>("highlighted-cell".into());
                    d.insert_temp("highlighted-cell".into(), self.id());
                    prev.is_some_and(|id| id != self.id())
                });
                let mut offset = 0;
                let max_height = (ui.available_height() - 120.).max(105.);
                let packages = TopBottomPanel::bottom("required-packages")
                    .resizable(true)
                    .default_height(145.)
                    .height_range(105.0..=max_height)
                    .frame(Frame::NONE.inner_margin(Margin::symmetric(0, 6)))
                    .show_inside(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong("Required packages");
                            if ui.small_button("Copy").clicked() {
                                ctx.copy_text(src.packages.clone())
                            }
                            if ui
                                .small_button("Full document")
                                .on_hover_text("Copy standalone LaTeX document")
                                .clicked()
                            {
                                ctx.copy_text(src.document())
                            }
                        });
                        ScrollArea::vertical()
                            .id_salt("packages")
                            .min_scrolled_height(0.)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if src.packages.is_empty() {
                                    ui.weak("No additional packages");
                                } else {
                                    ui.add(
                                        Label::new(
                                            RichText::new(src.packages.as_str()).monospace(),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                    });
                divider_grip(ctx, &packages.response, false);
                let height = ui.available_height();
                ScrollArea::vertical()
                    .id_salt("code")
                    .auto_shrink([false, false])
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.;
                        for (i, line) in src.code.lines().enumerate() {
                            ui.horizontal_top(|ui| {
                                if self.prefs.numbers {
                                    ui.weak(RichText::new(format!("{:>3}", i + 1)).monospace());
                                }
                                let mut job = text::LayoutJob::default();
                                let mut cmd = false;
                                for (j, ch) in line.char_indices() {
                                    cmd = ch == '\\' || (cmd && ch.is_ascii_alphabetic());
                                    let pos = offset + j;
                                    let found = self
                                        .hit
                                        .is_some_and(|p| pos >= p && pos < p + self.query.len());
                                    let dark = ui.visuals().dark_mode;
                                    let fg = if cmd {
                                        if dark {
                                            Color32::from_rgb(112, 218, 207)
                                        } else {
                                            ACCENT
                                        }
                                    } else if "{}[]&".contains(ch) {
                                        if dark {
                                            Color32::LIGHT_BLUE
                                        } else {
                                            Color32::from_rgb(120, 69, 167)
                                        }
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    let bg = if found {
                                        Color32::from_rgba_unmultiplied(250, 167, 24, 120)
                                    } else if mark.is_some_and(|m| m.contains(&pos)) {
                                        Color32::from_rgba_unmultiplied(32, 163, 152, 43)
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    if let Some(last) = job.sections.last_mut()
                                        && last.format.color == fg
                                        && last.format.background == bg
                                    {
                                        job.text.push(ch);
                                        last.byte_range.end = job.text.len();
                                    } else {
                                        job.append(
                                            &ch.to_string(),
                                            0.,
                                            TextFormat {
                                                font_id: FontId::monospace(12.),
                                                color: fg,
                                                background: bg,
                                                ..Default::default()
                                            },
                                        );
                                    }
                                }
                                let res = ui.add(Label::new(job).wrap().selectable(true));
                                if follow
                                    && mark.is_some_and(|m| {
                                        m.start >= offset && m.start <= offset + line.len()
                                    })
                                {
                                    res.scroll_to_me(None);
                                }
                                if self.find_next
                                    && self
                                        .hit
                                        .is_some_and(|p| p >= offset && p <= offset + line.len())
                                {
                                    res.scroll_to_me(Some(Align::Center));
                                    self.find_next = false;
                                }
                            });
                            offset += line.len() + 1;
                        }
                    });
            });
        divider_grip(ctx, &panel.response, true);
    }
    pub fn dialogs(&mut self, ctx: &Context) {
        if self.new_dialog || (self.startup && !self.recovery) {
            let mut open = true;
            let mut window = Window::new("Create a table");
            if !self.startup {
                window = window.open(&mut open);
            }
            window
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    if self.startup {
                        ui.horizontal(|ui| {
                            ui.image((self.logo.id(), vec2(36., 36.)));
                            ui.heading("TabuTeX");
                        });
                        ui.separator();
                    }
                    Grid::new("newtable").spacing([18., 12.]).show(ui, |ui| {
                        ui.label("Environment");
                        combo(ui, "newenv", &mut self.options[2], &ENVS);
                        ui.end_row();
                        ui.label("Design");
                        combo(ui, "newstyle", &mut self.options[3], &STYLES);
                        ui.end_row();
                        ui.label("Rows");
                        ui.add(DragValue::new(&mut self.options[0]).range(1..=500));
                        ui.end_row();
                        ui.label("Columns");
                        ui.add(DragValue::new(&mut self.options[1]).range(1..=100));
                        ui.end_row();
                        ui.label("Width");
                        mm(ui, "", &mut self.new_width, 5.);
                        ui.end_row();
                        ui.label("Alignment");
                        combo(
                            ui,
                            "newalign",
                            &mut self.new_align,
                            &["Left", "Centre", "Right"],
                        );
                        ui.end_row();
                    });
                    ui.separator();
                    if ui
                        .add_sized(
                            [ui.available_width(), 34.],
                            Button::new(RichText::new("Create table").color(Color32::WHITE))
                                .fill(ACCENT),
                        )
                        .clicked()
                    {
                        let [n, m, e, k] = self.options;
                        let mut t = Table::new(n, m, e, k);
                        t.resize(self.new_width);
                        t.align = self.new_align;
                        self.install(t);
                    } else if self.startup
                        && ui
                            .add_sized([ui.available_width(), 30.], Button::new("Open project…"))
                            .clicked()
                    {
                        self.act(ctx, Action::Open);
                    }
                });
            self.new_dialog &= open;
        }
        if let Some(i) = self.settings {
            let mut open = true;
            Window::new(["Appearance","Editor preferences","LaTeX preferences","Export preferences","About TabuTeX","Editing and shortcuts","Split cell"][i]).open(&mut open).collapsible(false).show(ctx,|ui|{match i{
 0=>{self.theme(ui);ui.checkbox(&mut self.prefs.adaptive,"Adapt paper to dark mode");ui.checkbox(&mut self.prefs.guides,"Show hidden border guides");}
 1=>{ui.checkbox(&mut self.prefs.autosave,"Recovery snapshot every 15 seconds");ui.add(Slider::new(&mut self.prefs.zoom,0.3..=3.).text("Initial zoom"));}
 2=>{ui.checkbox(&mut self.prefs.numbers,"Line numbers");ui.add(Slider::new(&mut self.prefs.indent,0..=8).text("Indent spaces"));}
 3=>{ui.add(Slider::new(&mut self.prefs.dpi,72..=1200).text("PNG resolution (dpi)"));ui.label("PDF, SVG and PNG exports run Tectonic and pdftocairo.\nOnly export projects with trusted LaTeX and image paths.");}
 4=>{ui.image((self.logo.id(),vec2(52.,52.)));ui.heading(concat!("TabuTeX ",env!("CARGO_PKG_VERSION")));ui.hyperlink_to("Matteo Frongillo",PROFILE);ui.label("MIT licence · GitHub icon by Font Awesome, CC BY 4.0\nNoto Sans · The Noto Project Authors, SIL OFL 1.1");}
 5=>{ui.label("Right-click a cell or border for actions.\nDouble-click a cell or press F2 to edit.\nDrag over cells or Shift-click to extend selection.\nClick a border to style it. Drag it to resize.\nDrag the round handle to move a block and the square to resize.\nCtrl+N / O / S    New / Open / Save\nCtrl+Z / Y    Undo / Redo\nCtrl+C / X / V    Copy / Cut / Paste\nTab / Shift+Tab    Next / previous cell\nCtrl+F    Find and replace\nCtrl+scroll    Zoom the canvas\nDrag or Shift-click headers, then right-click to edit rows or columns.\nMath previews update as you type in Properties.");}
 _=>{ui.add(DragValue::new(&mut self.split[0]).range(1..=50).prefix("Rows "));ui.add(DragValue::new(&mut self.split[1]).range(1..=50).prefix("Columns "));
 if ui.button("Split").clicked(){if let Err(e)=self.t.split(self.start,self.split[0],self.split[1]){self.error=e.to_string()}self.select(self.start);self.settings=None;}}
 }});
            if !open {
                self.settings = None
            }
        }
        if let Some(a) = self.pending {
            Modal::new("unsaved".into()).show(ctx, |ui| {
                ui.heading("Save changes?");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() && self.save(false, false) {
                        self.pending = None;
                        self.act(ctx, a)
                    }
                    if ui.button("Discard").clicked() {
                        self.pending = None;
                        self.act(ctx, a)
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending = None
                    }
                });
            });
        }
        if self.recovery {
            Modal::new("recover".into()).show(ctx, |ui| {
                ui.label("Restore the last autosaved project?");
                if ui.button("Restore").clicked() {
                    let res = (|| -> Result<()> {
                        let (p, t): (Option<PathBuf>, Table) =
                            serde_json::from_slice(&std::fs::read(config("recovery.json"))?)?;
                        t.validate()?;
                        self.startup = false;
                        self.reset();
                        self.t = t;
                        self.path = p;
                        self.saved = self
                            .path
                            .as_ref()
                            .and_then(|p| read(p).ok())
                            .unwrap_or_else(|| Table::new(1, 1, 0, 0));
                        Ok(())
                    })();
                    if let Err(e) = res {
                        self.error = e.to_string()
                    }
                    self.recovery = false;
                }
                if ui.button("Discard").clicked() {
                    self.recovery = false;
                    self.clear_recovery();
                }
            });
        }
        if !self.error.is_empty() {
            Modal::new("error".into()).show(ctx, |ui| {
                ui.heading("TabuTeX");
                ui.set_max_width(520.);
                ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                    ui.label(&self.error);
                });
                if ui.button("Close").clicked() {
                    self.error.clear()
                }
            });
        }
    }
}

fn command(ui: &mut Ui, label: &str, keys: &str, enabled: bool) -> bool {
    if ui
        .add_enabled(enabled, Button::new(label).shortcut_text(keys))
        .clicked()
    {
        ui.close();
        true
    } else {
        false
    }
}
impl App {
    fn clipboard_menu(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if command(ui, "Cut", "Ctrl+X", true) {
            self.copy(&ctx, true)
        }
        if command(ui, "Copy", "Ctrl+C", true) {
            self.copy(&ctx, false)
        }
        if command(ui, "Paste", "Ctrl+V", true) {
            ctx.send_viewport_cmd(ViewportCommand::RequestPaste)
        }
    }
    fn insert_menu(&mut self, ui: &mut Ui) {
        for (i, k) in KINDS.iter().enumerate() {
            if button(ui, k) {
                self.insert(i)
            }
        }
        ui.separator();
        for (name, col, op) in [
            ("Row above", false, 0),
            ("Row below", false, 5),
            ("Column left", true, 0),
            ("Column right", true, 5),
        ] {
            if button(ui, name) {
                self.axis(col, op)
            }
        }
    }
    fn structure_menu(&mut self, ui: &mut Ui) {
        let span = self.t.spans()[&self.id()];
        let merged = span.0 != span.2 || span.1 != span.3;
        if command(ui, "Merge cells", "", self.area() != span) {
            self.merge()
        }
        if button(ui, "Split cell…") {
            self.settings = Some(6)
        }
        if merged && button(ui, "Unmerge cells") {
            self.t.unmerge(self.start);
            self.select(self.start)
        }
    }
    fn cell_menu(&mut self, ui: &mut Ui) {
        let Area(r, c, x, y) = self.area();
        let a = address((r, c));
        ui.strong(if self.start == self.end {
            format!("Cell {a}")
        } else {
            format!("Selection {a} – {}", address((x, y)))
        });
        ui.separator();
        if command(ui, "Edit content", "F2", true) {
            self.inline = true;
            self.focus = true;
            self.props = true;
        }
        ui.menu_button("Insert", |ui| self.insert_menu(ui));
        self.clipboard_menu(ui);
        ui.separator();
        self.structure_menu(ui);
        if button(ui, "Cell properties") {
            self.props = true;
            self.tab = 0;
        }
    }
    fn rule_type(&mut self, ui: &mut Ui) {
        let old = self.brush.kind;
        let vertical = matches!(self.edge, Some(Edge(false, ..)));
        ComboBox::from_id_salt("rule_type")
            .width(124.)
            .height(370.)
            .selected_text(if vertical && old == 1 {
                "Solid"
            } else {
                RULES[old]
            })
            .show_ui(ui, |ui| {
                for (i, title) in RULES.iter().enumerate() {
                    if vertical && matches!(i, 2..=5 | 9) {
                        continue;
                    }
                    ui.selectable_value(
                        &mut self.brush.kind,
                        i,
                        if vertical && i == 1 { "Solid" } else { *title },
                    );
                }
            });
        if old != self.brush.kind {
            self.brush.pt = Line::new(self.brush.kind).pt;
            self.brush.trim = [0.; 2];
        }
    }
    fn rule_width(&mut self, ui: &mut Ui) {
        ui.add(
            DragValue::new(&mut self.brush.pt)
                .range(0.05..=10.)
                .speed(0.05)
                .suffix(" pt"),
        )
        .on_hover_text("Line thickness");
    }
    fn line_menu(&mut self, ui: &mut Ui, e: Edge) {
        let Edge(horizontal, r, c) = e;
        ui.strong(if horizontal {
            format!("Horizontal line {}", r + 1)
        } else {
            format!("Vertical line {}", c + 1)
        });
        ui.separator();
        let old = self.brush;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.whole, false, "Segment");
            ui.selectable_value(&mut self.whole, true, "Full line");
        });
        Grid::new("line_controls")
            .spacing([12., 7.])
            .show(ui, |ui| {
                ui.label("Type");
                self.rule_type(ui);
                ui.end_row();
                ui.label("Thickness");
                self.rule_width(ui);
                ui.end_row();
                ui.label("Colour");
                ui.horizontal(|ui| paint(ui, "", &mut self.brush.color));
                ui.end_row();
                if self.brush.kind == 5 {
                    ui.label("Left trim");
                    mm(ui, "", &mut self.brush.trim[0], 0.);
                    ui.end_row();
                    ui.label("Right trim");
                    mm(ui, "", &mut self.brush.trim[1], 0.);
                    ui.end_row();
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Remove line").clicked() {
                self.brush = Line::new(0);
                ui.close()
            }
            if ui
                .add(Button::new(RichText::new("Apply").color(Color32::WHITE)).fill(ACCENT))
                .clicked()
            {
                self.apply_edge(e, self.brush);
                ui.close()
            }
        });
        if old != self.brush {
            self.apply_edge(e, self.brush)
        }
    }
    fn header_menu(&mut self, ui: &mut Ui, col: bool) {
        let (a, b) = self.header_range(col);
        let n = if col {
            self.t.cols.len()
        } else {
            self.t.rows.len()
        };
        let count = b - a + 1;
        let names = if col {
            (
                "Column", "Columns", "column", "columns", "left", "right", "Width",
            )
        } else {
            ("Row", "Rows", "row", "rows", "above", "below", "Height")
        };
        let label = |i| {
            if col {
                crate::panels::col(i)
            } else {
                (i + 1).to_string()
            }
        };
        let noun = if count == 1 {
            names.2.to_owned()
        } else {
            format!("{count} {}", names.3)
        };
        ui.strong(if count == 1 {
            format!("{} {}", names.0, label(a))
        } else {
            format!("{} {}–{}", names.1, label(a), label(b))
        });
        ui.separator();
        let mut value = if col {
            self.t.cols[a]
        } else {
            self.t.rows[a].height
        };
        ui.horizontal(|ui| {
            ui.label("Resize");
            if mm(ui, names.6, &mut value, 1.) {
                if col {
                    self.t.cols[a..=b].fill(value);
                    self.t.width = self.t.base_width();
                } else {
                    for row in &mut self.t.rows[a..=b] {
                        row.height = value
                    }
                }
            }
        });
        ui.separator();
        let room = n + count <= if col { 100 } else { 500 };
        for (text, op, enabled) in [
            (format!("Add {noun} {}", names.4), 0, room),
            (format!("Add {noun} {}", names.5), 5, room),
            (format!("Duplicate {noun}"), 1, room),
            (if col { "Move left" } else { "Move up" }.into(), 3, a > 0),
            (
                if col { "Move right" } else { "Move down" }.into(),
                4,
                b + 1 < n,
            ),
            (format!("Remove {noun}"), 2, count < n),
        ] {
            if op == 2 {
                ui.separator();
            }
            if command(ui, &text, "", enabled) {
                self.axis(col, op);
                return;
            }
        }
    }
    pub fn canvas_menu(&mut self, res: &Response) {
        let Some(pos) = self.context_at else { return };
        let mut open = true;
        // Combo boxes and the colour picker use their own popup while the editor stays anchored.
        let behavior = if Popup::is_any_open(&res.ctx)
            || res
                .ctx
                .input(|i| i.pointer.button_released(PointerButton::Secondary))
        {
            PopupCloseBehavior::IgnoreClicks
        } else {
            PopupCloseBehavior::CloseOnClickOutside
        };
        Popup::context_menu(res)
            .at_position(pos)
            .open_bool(&mut open)
            .close_behavior(behavior)
            .show(|ui| {
                ui.set_min_width(if self.edge.is_some() { 205. } else { 179. });
                if let Some(col) = self.header_axis {
                    self.header_menu(ui, col)
                } else if let Some(e) = self.edge {
                    self.line_menu(ui, e)
                } else {
                    self.cell_menu(ui)
                }
            });
        if !open {
            self.context_at = None;
        }
    }
}
