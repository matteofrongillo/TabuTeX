use super::*;
use std::sync::Arc;
fn ticks(start: f32, lengths: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut v = vec![start];
    for x in lengths {
        v.push(v.last().unwrap() + x)
    }
    v
}
fn index(v: &[f32], x: f32) -> usize {
    v.partition_point(|&a| a <= x)
        .saturating_sub(1)
        .min(v.len() - 2)
}
fn block_text(b: &Block) -> String {
    match b.kind {
        1 => format!("Image {}", b.text.rsplit('/').next().unwrap_or("Image")),
        4 | 5 => b
            .text
            .lines()
            .enumerate()
            .map(|(i, v)| {
                let prefix = if b.kind == 4 {
                    "•".to_owned()
                } else {
                    match b.numbering {
                        1 => format!("{})", (b'a' + (i % 26) as u8) as char),
                        2 => format!(
                            "{}.",
                            ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x"][i % 10]
                        ),
                        _ => format!("{}.", i + 1),
                    }
                };
                format!(
                    "{}{prefix} {}",
                    " ".repeat(v.len() - v.trim_start().len()),
                    v.trim_start()
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        0 => b.text.replace(r"\$", "$"),
        _ => b.text.clone(),
    }
}
struct Draw {
    size: Vec2,
    text: Arc<Galley>,
    mixed: Option<inline::Layout>,
    image: Option<TextureId>,
    ink: Color32,
}
fn line(p: &Painter, mut ends: [Pos2; 2], l: Line, unit: f32, guide: bool, dark: bool) {
    let dir = (ends[1] - ends[0]).normalized();
    if l.kind == 5 {
        ends[0] += dir * l.trim[0] * unit;
        ends[1] -= dir * l.trim[1] * unit
    }
    let width = (l.pt * unit * 0.35146).max(1.);
    let ink = if dark && l.color == [0; 3] {
        Color32::WHITE
    } else {
        color(l.color)
    };
    let stroke = Stroke::new(width, ink);
    match l.kind {
        0 => {
            if guide {
                p.extend(Shape::dashed_line(
                    &ends,
                    (0.8, Color32::from_gray(171)),
                    3.,
                    3.,
                ))
            }
        }
        6 => p.extend(Shape::dashed_line(&ends, stroke, 7., 4.)),
        7 => p.extend(Shape::dotted_line(&ends, ink, width + 3., width * 0.6)),
        8 => {
            for sign in [-1., 1.] {
                let offset = dir.rot90() * sign * (width + 1.);
                p.line_segment(ends.map(|x| x + offset), stroke);
            }
        }
        _ => {
            p.line_segment(ends, stroke);
        }
    }
}
impl App {
    pub fn canvas(&mut self, ctx: &Context) {
        let dark = self.prefs.adaptive && ctx.style().visuals.dark_mode;
        let paper = if dark {
            Color32::from_rgb(43, 48, 54)
        } else {
            Color32::WHITE
        };
        let desk = if ctx.style().visuals.dark_mode {
            Color32::from_rgb(29, 33, 39)
        } else {
            Color32::from_rgb(234, 239, 244)
        };
        CentralPanel::default()
            .frame(Frame::new().fill(desk).inner_margin(12))
            .show(ctx, |ui| {
                if self.inline {
                    ui.horizontal(|ui| {
                        ui.strong(panels::address(self.start));
                        ui.label("Edit");
                        let id = self.id();
                        let b = &mut self.t.cells.get_mut(&id).unwrap().blocks[self.block];
                        let edit = ui.add(
                            TextEdit::multiline(&mut b.text)
                                .id(Id::new(("inline", id, self.block)))
                                .desired_width(ui.available_width())
                                .desired_rows(1),
                        );
                        if self.focus {
                            edit.request_focus();
                            self.focus = false
                        } else if edit.lost_focus()
                            || ctx.input(|i| {
                                i.key_pressed(Key::Escape)
                                    || i.key_pressed(Key::Enter) && !i.modifiers.shift
                            })
                        {
                            edit.surrender_focus();
                            self.inline = false;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.strong("Design");
                        ui.separator();
                        ui.label(ENVS[self.t.env]);
                        ui.weak(format!("{:.1} mm", self.t.base_width()));
                        if let Some(Edge(h, r, c)) = self.edge {
                            ui.label(format!(
                                "{} line {} · {}",
                                if h { "Horizontal" } else { "Vertical" },
                                if h { r + 1 } else { c + 1 },
                                RULES[self.t.line(Edge(h, r, c)).kind]
                            ));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Fit width").clicked() {
                                self.zoom = ((ui.available_width() + 140.)
                                    / (self.t.base_width() * 4.))
                                    .clamp(0.3, 3.)
                            }
                        });
                    });
                }
                ui.add_space(6.);
                ScrollArea::both()
                    .id_salt("canvas")
                    .scroll_source(scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
                    .show(ui, |ui| {
                        let grab = ui.id().with("middle_pan");
                        let middle = PointerButton::Middle;
                        if ctx.input(|i| i.pointer.button_pressed(middle)) {
                            let inside = self.context_at.is_none()
                                && ui.rect_contains_pointer(ui.clip_rect());
                            ctx.data_mut(|d| d.insert_temp(grab, inside));
                        }
                        if ctx.input(|i| i.pointer.button_down(middle))
                            && ctx.data(|d| d.get_temp::<bool>(grab).unwrap_or(false))
                        {
                            ctx.set_cursor_icon(CursorIcon::Grabbing);
                            if ctx.current_pass_index() == 0
                                && !ctx.input(|i| i.pointer.button_pressed(middle))
                            {
                                ui.scroll_with_delta_animation(
                                    ctx.input(|i| i.pointer.delta()),
                                    egui::style::ScrollAnimation::none(),
                                );
                            }
                        }
                        // One change per wheel event, independent of redraws and scroll smoothing.
                        if ctx.current_pass_index() == 0
                            && self.context_at.is_none()
                            && ui.rect_contains_pointer(ui.clip_rect())
                        {
                            ctx.input(|i| {
                                for event in &i.events {
                                    match event {
                                        Event::MouseWheel {
                                            unit,
                                            delta,
                                            modifiers,
                                        } if modifiers.ctrl || i.modifiers.ctrl => {
                                            let steps = match unit {
                                                MouseWheelUnit::Line => delta.y,
                                                MouseWheelUnit::Page => delta.y.signum(),
                                                MouseWheelUnit::Point => delta.y / 40.,
                                            };
                                            self.zoom = (self.zoom + 0.1 * steps).clamp(0.3, 3.);
                                        }
                                        Event::Zoom(factor) => {
                                            self.zoom = (self.zoom * factor).clamp(0.3, 3.)
                                        }
                                        _ => (),
                                    }
                                }
                            });
                        }
                        self.math.begin_frame();
                        let unit = 4. * self.zoom;
                        let spans = self.t.spans();
                        let area = self.area();
                        let root = base(&self.path);
                        let mut heights: Vec<f32> = self
                            .t
                            .rows
                            .iter()
                            .map(|r| (r.height + r.above + r.below) * unit)
                            .collect();
                        let mut layout = HashMap::new();
                        for (&id, &Area(r, c, x, y)) in &spans {
                            let cell = &self.t.cells[&id];
                            let [top, bottom, left, right] = cell.pad;
                            let width = (self.t.cols[c..=y].iter().sum::<f32>() - left - right)
                                .max(1.)
                                * unit;
                            let mut total =
                                (top + bottom + self.t.rows[r].above + self.t.rows[x].below) * unit;
                            for (i, b) in cell.blocks.iter().enumerate() {
                                let ink = if dark && cell.bg == WHITE && b.color == [0; 3] {
                                    Color32::WHITE
                                } else {
                                    color(b.color)
                                };
                                let limit = if b.size[0] > 0. {
                                    (b.size[0] * unit).min(width)
                                } else {
                                    width
                                };
                                let font =
                                    if matches!(b.kind, 2 | 3 | 6) && !inline::mixed_sentence(b) {
                                        FontId::monospace(b.font * unit * 0.35)
                                    } else {
                                        FontId::new(
                                            b.font * unit * 0.35,
                                            FontFamily::Name(
                                                match (b.bold, b.italic) {
                                                    (false, false) => "CMU Roman",
                                                    (true, false) => "CMU Bold",
                                                    (false, true) => "CMU Italic",
                                                    (true, true) => "CMU Bold Italic",
                                                }
                                                .into(),
                                            ),
                                        )
                                    };
                                let mixed = inline::layout(
                                    ui.painter(),
                                    &mut self.math,
                                    b,
                                    &font,
                                    ink,
                                    (limit - b.indent * unit).max(1.),
                                );
                                let texture = if mixed.is_some() {
                                    None
                                } else if b.kind == 1 {
                                    let path = root.join(&b.text);
                                    self.images
                                        .entry(path.clone())
                                        .or_insert_with(|| {
                                            preview(&path)
                                                .ok()
                                                .map(|img| texture(ctx, &b.text, img))
                                        })
                                        .as_ref()
                                } else {
                                    self.math.preview(ctx, b, ink)
                                };
                                let text = ui.painter().layout(
                                    if mixed.is_some() {
                                        String::new()
                                    } else {
                                        block_text(b)
                                    },
                                    font,
                                    ink,
                                    (limit - b.indent * unit).max(1.),
                                );
                                let size = if let Some(flow) = &mixed {
                                    vec2(
                                        if b.size[0] > 0. { limit } else { flow.size.x },
                                        flow.size.y.max(b.size[1] * unit),
                                    )
                                } else if let Some(img) = texture {
                                    if b.kind != 1 {
                                        let natural = img.size_vec2()
                                            * (b.font * unit * 0.35 / math::PIXELS_PER_EM);
                                        let max_height = if b.size[1] > 0. {
                                            b.size[1] * unit
                                        } else {
                                            f32::INFINITY
                                        };
                                        natural
                                            * (limit / natural.x)
                                                .min(max_height / natural.y)
                                                .min(1.)
                                    } else {
                                        let natural = limit * img.aspect_ratio().recip();
                                        let h = b.size[1] * unit;
                                        if h <= 0. {
                                            vec2(limit, natural)
                                        } else if b.lock {
                                            vec2(limit, natural) * (h / natural).min(1.)
                                        } else {
                                            vec2(limit, h)
                                        }
                                    }
                                } else {
                                    vec2(
                                        if b.size[0] > 0. {
                                            limit
                                        } else {
                                            text.size().x.max(6.).min(width)
                                        },
                                        text.size().y.max(b.size[1] * unit),
                                    )
                                };
                                total += size.y + b.offset[1].abs() * unit;
                                layout.insert(
                                    (id, i),
                                    Draw {
                                        size,
                                        text,
                                        mixed,
                                        image: texture.map(|v| v.id()),
                                        ink,
                                    },
                                );
                            }
                            heights[x] += (total - heights[r..=x].iter().sum::<f32>()).max(0.);
                        }
                        let size = vec2(
                            self.t.base_width() * unit + 92.,
                            heights.iter().sum::<f32>() + 110.,
                        )
                        .max(ui.available_size());
                        let (rect, res) = ui.allocate_exact_size(size, Sense::click_and_drag());
                        let p = ui.painter().clone();
                        let origin = rect.min
                            + vec2(((size.x - self.t.base_width() * unit) * 0.5).max(44.), 58.);
                        let xs = ticks(origin.x, self.t.cols.iter().map(|w| w * unit));
                        let ys = ticks(origin.y, heights.into_iter());
                        let n = self.t.rows.len();
                        let m = self.t.cols.len();
                        let table = Rect::from_min_max(origin, pos2(xs[m], ys[n]));
                        let sheet = table.expand2(vec2(30., 35.));
                        p.rect_filled(
                            sheet.translate(vec2(0., 2.)),
                            7,
                            Color32::from_black_alpha(22),
                        );
                        p.rect_filled(sheet, 7, paper);
                        if let Some(col) = self.header_axis {
                            let (a, b) = self.header_range(col);
                            let band = if col {
                                Rect::from_min_max(pos2(xs[a], sheet.top()), pos2(xs[b + 1], ys[0]))
                            } else {
                                Rect::from_min_max(
                                    pos2(sheet.left(), ys[a]),
                                    pos2(xs[0], ys[b + 1]),
                                )
                            };
                            p.rect_filled(
                                band,
                                3,
                                Color32::from_rgba_unmultiplied(20, 170, 155, 52),
                            );
                        }
                        let muted = Color32::from_rgb(121, 139, 151);
                        for c in 0..m {
                            p.text(
                                pos2((xs[c] + xs[c + 1]) * 0.5, ys[0] - 17.),
                                Align2::CENTER_CENTER,
                                panels::address((0, c)).trim_end_matches('1'),
                                FontId::monospace(12.),
                                muted,
                            );
                        }
                        for r in 0..n {
                            p.text(
                                pos2(xs[0] - 16., (ys[r] + ys[r + 1]) * 0.5),
                                Align2::CENTER_CENTER,
                                (r + 1).to_string(),
                                FontId::monospace(12.),
                                muted,
                            );
                        }
                        let region = |Area(r, c, x, y): Area| {
                            Rect::from_min_max(pos2(xs[c], ys[r]), pos2(xs[y + 1], ys[x + 1]))
                        };
                        let pointer = ctx
                            .pointer_hover_pos()
                            .filter(|&pos| rect.contains(pos) && ui.rect_contains_pointer(rect));
                        // Test each header strip directly, even when an editor had focus on press.
                        let column_band = Rect::from_min_max(
                            pos2(table.left(), sheet.top()),
                            pos2(table.right(), table.top() - 3.),
                        );
                        let row_band = Rect::from_min_max(
                            pos2(sheet.left(), table.top()),
                            pos2(table.left() - 3., table.bottom()),
                        );
                        let corner = Rect::from_min_max(sheet.min, table.min);
                        let center = corner.center();
                        p.add(Shape::convex_polygon(
                            vec![
                                center + vec2(-6., 6.),
                                center + vec2(6., -6.),
                                center + vec2(6., 6.),
                            ],
                            muted,
                            Stroke::NONE,
                        ));
                        if let Some(pos) = pointer {
                            let hot = if corner.contains(pos) {
                                Some(corner)
                            } else if column_band.contains(pos) {
                                let c = index(&xs, pos.x);
                                Some(Rect::from_min_max(
                                    pos2(xs[c], column_band.top()),
                                    pos2(xs[c + 1], column_band.bottom()),
                                ))
                            } else if row_band.contains(pos) {
                                let r = index(&ys, pos.y);
                                Some(Rect::from_min_max(
                                    pos2(row_band.left(), ys[r]),
                                    pos2(row_band.right(), ys[r + 1]),
                                ))
                            } else {
                                None
                            };
                            if let Some(hover) = hot {
                                p.rect_filled(
                                    hover,
                                    3,
                                    Color32::from_rgba_unmultiplied(30, 170, 160, 45),
                                );
                            }
                        }
                        let mut handle = None;
                        let mut under = None;
                        let active = self.id();
                        for (&id, &q) in &spans {
                            let bounds = region(q);
                            if !bounds.intersects(p.clip_rect()) {
                                continue;
                            }
                            let cell = &self.t.cells[&id];
                            let [top, bottom, left, right] = cell.pad;
                            if cell.bg != WHITE {
                                p.rect_filled(bounds, 0, color(cell.bg));
                            }
                            let inner = Rect::from_min_max(
                                bounds.min + vec2(left, top + self.t.rows[q.0].above) * unit,
                                bounds.max - vec2(right, bottom + self.t.rows[q.2].below) * unit,
                            );
                            let selected = area.contains((q.0, q.1));
                            if selected {
                                p.rect_filled(
                                    bounds,
                                    0,
                                    Color32::from_rgba_unmultiplied(17, 169, 150, 24),
                                );
                            }
                            let clip = p.with_clip_rect(bounds.intersect(p.clip_rect()));
                            let mut prev = inner.top();
                            let mut rest = cell
                                .blocks
                                .iter()
                                .enumerate()
                                .map(|(i, b)| layout[&(id, i)].size.y + b.offset[1].abs() * unit)
                                .sum::<f32>();
                            for (i, b) in cell.blocks.iter().enumerate() {
                                let d = &layout[&(id, i)];
                                let space = inner.size() - d.size;
                                let x = (inner.left()
                                    + space.x * (b.align % 3) as f32 / 2.
                                    + (b.offset[0] + b.indent) * unit)
                                    .clamp(
                                        inner.left(),
                                        (inner.right() - d.size.x).max(inner.left()),
                                    );
                                let y = (inner.top()
                                    + space.y * (b.align / 3) as f32 / 2.
                                    + b.offset[1] * unit)
                                    .clamp(
                                        prev,
                                        (inner.bottom() - rest + b.offset[1].max(0.) * unit)
                                            .max(prev),
                                    );
                                let dest = Rect::from_min_size(pos2(x, y), d.size);
                                prev = dest.bottom();
                                rest -= d.size.y + b.offset[1].abs() * unit;
                                if let Some(flow) = &d.mixed {
                                    let offset =
                                        (dest.width() - flow.size.x) * (b.align % 3) as f32 / 2.;
                                    flow.paint(&clip, dest.min + vec2(offset, 0.), d.ink, b)
                                } else if let Some(img) = d.image {
                                    clip.image(
                                        img,
                                        dest,
                                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    clip.galley(dest.min, d.text.clone(), d.ink);
                                    if b.underline {
                                        clip.line_segment(
                                            [dest.left_bottom(), dest.right_bottom()],
                                            (1., d.ink),
                                        );
                                    }
                                }
                                if pointer.is_some_and(|p| dest.contains(p)) {
                                    under = Some(i)
                                }
                                if id == active
                                    && self.block == i
                                    && self.start == self.end
                                    && !self.inline
                                    && self.edge.is_none()
                                {
                                    for (resize, pt) in [(false, dest.min), (true, dest.max)] {
                                        let h = Rect::from_center_size(pt, vec2(8., 8.));
                                        if resize {
                                            clip.rect_filled(h, 1, ACCENT);
                                        } else {
                                            clip.circle_filled(pt, 4., ACCENT);
                                        }
                                        if pointer.is_some_and(|v| h.expand(2.).contains(v)) {
                                            handle = Some(Drag::Move(id, i, resize));
                                        }
                                    }
                                }
                            }
                        }
                        let mut nearby = None;
                        let mut nearest = 4.;
                        for h in [true, false] {
                            let lines = if h { &self.t.h } else { &self.t.v };
                            for (r, row) in lines.iter().enumerate() {
                                for (c, &l) in row.iter().enumerate() {
                                    let edge = Edge(h, r, c);
                                    if !latex::visible(&self.t, edge) {
                                        continue;
                                    }
                                    let a = pos2(xs[c], ys[r]);
                                    let b = if h {
                                        pos2(xs[c + 1], ys[r])
                                    } else {
                                        pos2(xs[c], ys[r + 1])
                                    };
                                    let distance = pointer.map_or(f32::INFINITY, |pos| {
                                        Rect::from_two_pos(a, b).distance_to_pos(pos)
                                    });
                                    let over = distance <= 4.;
                                    if distance <= nearest {
                                        nearest = distance;
                                        nearby = Some(edge)
                                    }
                                    line(&p, [a, b], l, unit, self.prefs.guides, dark);
                                    if over
                                        || self.edge == Some(edge)
                                        || self.whole
                                            && self.edge.is_some_and(|Edge(k, i, j)| {
                                                h == k && if h { r == i } else { c == j }
                                            })
                                    {
                                        p.circle_filled(a, 3., ACCENT);
                                        p.circle_filled(b, 3., ACCENT);
                                    }
                                }
                            }
                        }
                        if self.edge.is_none() {
                            p.rect_stroke(region(area), 0, (1.8, ACCENT), StrokeKind::Inside);
                        }
                        if self.reveal_cell {
                            ui.scroll_to_rect(region(spans[&active]).expand(6.), None);
                            self.reveal_cell = false;
                        }
                        if let Some(pos) = pointer {
                            let cell = (index(&ys, pos.y), index(&xs, pos.x));
                            if handle.is_some() {
                                ctx.set_cursor_icon(CursorIcon::Grab)
                            } else if let Some(Edge(h, ..)) = nearby {
                                ctx.set_cursor_icon(if h {
                                    CursorIcon::ResizeVertical
                                } else {
                                    CursorIcon::ResizeHorizontal
                                })
                            }
                            let header = if column_band.contains(pos) {
                                Some((true, cell.1))
                            } else if row_band.contains(pos) {
                                Some((false, cell.0))
                            } else {
                                None
                            };
                            if header.is_some() || corner.contains(pos) {
                                ctx.set_cursor_icon(CursorIcon::PointingHand)
                            }
                            if ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary))
                                || (res.secondary_clicked() && self.context_at.is_none())
                            {
                                self.drag = None;
                                self.inline = false;
                                self.focus = false;
                                if let Some((col, i)) = header {
                                    let (a, b) = self.header_range(col);
                                    if self.header_axis != Some(col) || !(a..=b).contains(&i) {
                                        self.select_headers(col, i, i);
                                    }
                                    self.context_at = Some(pos);
                                } else if let Some(e) = nearby {
                                    self.header_axis = None;
                                    self.edge = Some(e);
                                    self.brush = self.t.line(e);
                                    self.tool = 0;
                                    self.context_at = Some(pos);
                                } else if table.contains(pos) {
                                    if !area.contains(cell) || self.start == self.end {
                                        self.select(cell);
                                        self.block = under.unwrap_or_default();
                                    }
                                    self.header_axis = None;
                                    self.edge = None;
                                    self.context_at = Some(pos);
                                } else {
                                    self.context_at = None;
                                }
                            } else if corner.contains(pos)
                                && ctx.input(|i| i.pointer.primary_pressed())
                                && self.context_at.is_none()
                            {
                                self.select_all_cells();
                                ctx.memory_mut(|m| m.stop_text_input());
                            } else if res.double_clicked()
                                && table.contains(pos)
                                && nearby.is_none()
                            {
                                self.select(cell);
                                self.block = under.unwrap_or_default();
                                self.inline = true;
                                self.focus = true;
                                self.props = true;
                            } else if ctx.input(|i| i.pointer.primary_pressed())
                                && !self.inline
                                && self.context_at.is_none()
                            {
                                if handle.is_some() && self.tool == 0 {
                                    self.drag = handle;
                                } else if let Some(e) = nearby {
                                    self.header_axis = None;
                                    match self.tool {
                                        1 => self.apply_edge(e, self.brush),
                                        2 => self.apply_edge(e, Line::new(0)),
                                        3 => {
                                            self.brush = self.t.line(e);
                                            self.tool = 1;
                                        }
                                        _ => {
                                            self.brush = self.t.line(e);
                                            self.tab = 1;
                                            self.drag = Some(Drag::Edge(e));
                                        }
                                    }
                                    self.edge = Some(e);
                                } else if table.contains(pos) {
                                    self.header_axis = None;
                                    if ctx.input(|i| i.modifiers.shift) {
                                        self.end = cell
                                    } else {
                                        self.select(cell);
                                        self.block = under.unwrap_or_default();
                                    }
                                    self.drag = Some(Drag::Select);
                                } else if let Some((col, i)) = header {
                                    let anchor = if self.header_axis == Some(col)
                                        && ctx.input(|i| i.modifiers.shift)
                                    {
                                        if col { self.start.1 } else { self.start.0 }
                                    } else {
                                        i
                                    };
                                    self.select_headers(col, anchor, i);
                                    self.drag = Some(Drag::Header(col));
                                }
                            }
                            if res.dragged_by(PointerButton::Primary)
                                && self.header_axis.is_none()
                                && let Some(e) = nearby
                                && matches!(self.tool, 1 | 2)
                            {
                                self.apply_edge(
                                    e,
                                    if self.tool == 2 {
                                        Line::new(0)
                                    } else {
                                        self.brush
                                    },
                                )
                            }
                        }
                        if res.dragged()
                            && let Some(drag) = self.drag
                            && let Some(pos) = res.interact_pointer_pos()
                        {
                            let delta = ctx.input(|i| i.pointer.delta()) / unit;
                            match drag {
                                Drag::Header(col) => {
                                    let (anchor, head) = if col {
                                        (self.start.1, index(&xs, pos.x))
                                    } else {
                                        (self.start.0, index(&ys, pos.y))
                                    };
                                    self.select_headers(col, anchor, head)
                                }
                                Drag::Select => self.end = (index(&ys, pos.y), index(&xs, pos.x)),
                                Drag::Edge(Edge(h, r, c)) => {
                                    if h {
                                        let row = &mut self.t.rows[r.saturating_sub(1)];
                                        row.height = (row.height
                                            + if r == 0 { -delta.y } else { delta.y })
                                        .max(1.);
                                    } else {
                                        let j = c.saturating_sub(1);
                                        let diff = if c == 0 { -delta.x } else { delta.x };
                                        let diff = diff.max(1. - self.t.cols[j]);
                                        let diff = if c > 0 && c < m {
                                            let d = diff.min(self.t.cols[c] - 1.);
                                            self.t.cols[c] -= d;
                                            d
                                        } else {
                                            diff
                                        };
                                        self.t.cols[j] += diff;
                                        self.t.width = self.t.base_width();
                                    }
                                }
                                Drag::Move(id, i, resize) => {
                                    let d = &layout[&(id, i)];
                                    let cell = self.t.cells.get_mut(&id).unwrap();
                                    let [top, bottom, left, right] = cell.pad;
                                    let size = region(spans[&id]).size() / unit
                                        - vec2(left + right, top + bottom);
                                    let b = &mut cell.blocks[i];
                                    if resize {
                                        b.size[0] =
                                            (d.size.x / unit + delta.x).clamp(1., size.x.max(1.));
                                        if b.kind == 1 && b.lock {
                                            b.size[1] = 0.
                                        } else {
                                            b.size[1] = (d.size.y / unit + delta.y).max(1.)
                                        }
                                    } else {
                                        let avail = (size - d.size / unit).max(Vec2::ZERO);
                                        let anchor = vec2(
                                            (b.align % 3) as f32 * avail.x / 2.,
                                            (b.align / 3) as f32 * avail.y / 2.,
                                        );
                                        let offset = (vec2(b.offset[0], b.offset[1]) + delta)
                                            .clamp(-anchor, avail - anchor);
                                        b.offset = [offset.x, offset.y];
                                    }
                                }
                            }
                        }
                        self.canvas_menu(&res);
                        if !ctx.input(|i| i.pointer.primary_down()) {
                            self.drag = None
                        }
                    });
            });
    }
}
