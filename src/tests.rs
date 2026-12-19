use super::*;
use std::{fs, path::Path};
fn source(t: &Table) -> latex::Source {
    latex::generate(t, 2, Path::new("."))
}
fn balanced(text: &str) {
    let mut depth = 0;
    let mut escape = false;
    for ch in text.chars() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' => escape = true,
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => (),
        }
        assert!(depth >= 0, "{text}");
    }
    assert_eq!(depth, 0, "{text}");
}
#[test]
fn all_environments_and_styles() {
    for (i, env) in [
        "tabular",
        "tabular",
        "tabular*",
        "tabularx",
        "longtable",
        "tabular",
        "tblr",
        "longtblr",
        "tabularx",
    ]
    .iter()
    .enumerate()
    {
        for k in 0..6 {
            let mut t = Table::new(4, 3, i, k);
            t.caption = "Rate & time".into();
            t.label = "tab:test".into();
            t.header = 1;
            t.footer = 1;
            let s = source(&t);
            assert!(s.warnings.is_empty());
            assert!(s.code.contains(&format!("\\begin{{{env}}}")));
            assert!(s.code.contains(&format!("\\end{{{env}}}")));
            assert_eq!(s.marks.len(), 12);
            balanced(&s.document());
            assert!(s.code.contains(r"Rate \& time"));
            if i == 4 {
                assert!(s.code.contains("\\endhead") && s.code.contains("\\endfoot"))
            }
            if i == 7 {
                assert!(s.code.contains("rowhead=1, rowfoot=1"))
            }
            if matches!(i, 4 | 7) {
                assert!(!s.code.contains("\\begin{table}"))
            }
        }
    }
}
#[test]
fn booktabs_and_escaping() {
    let mut t = Table::new(3, 3, 0, 2);
    t.cells.get_mut(&1).unwrap().blocks[0].text = "G_1 % & $ # {x} ~ ^ \\".into();
    let s = source(&t);
    assert!(s.packages.contains("{booktabs}"));
    assert!(!s.code.contains("TabuTeXCell"));
    let b = &s.code[s.marks[&1].clone()];
    assert!(
        b.contains(r"G\_1 \% \& \$ \# \{x\} \textasciitilde{} \textasciicircum{} \textbackslash{}")
    );
    for rule in ["toprule", "midrule", "bottomrule"] {
        assert!(s.code.contains(rule))
    }
}
#[test]
fn merge_split_preserves_neighbours() {
    let mut t = Table::new(3, 3, 1, 1);
    let neighbour = t.id((1, 0));
    let other = t.id((0, 1));
    let w = t.base_width();
    t.split((1, 1), 2, 3).unwrap();
    assert_eq!(t.spans()[&neighbour], Area(1, 0, 2, 0));
    assert_eq!(t.spans()[&other], Area(0, 1, 0, 3));
    assert!((w - t.base_width()).abs() < 0.001);
    assert_eq!(t.spans().len(), 14);
    assert!(!latex::visible(&t, Edge(true, 2, 0)));
    t.merge(t.area((1, 1), (2, 3)));
    t.validate().unwrap();
    assert_eq!(t.spans().len(), 9);
    let s = source(&t);
    assert!(s.code.contains("\\multirow{2}"));
    assert!(s.code.contains("\\multicolumn{3}"));
    t.unmerge((2, 3));
    t.validate().unwrap();
    assert_eq!(t.spans().len(), 14);
}
#[test]
fn grid_operations_are_transactional() {
    for col in [false, true] {
        let mut t = Table::new(4, 4, 1, 1);
        for a in [0, 1, 2, 3, 4] {
            t.axis(col, 1, a).unwrap();
            t.validate().unwrap();
        }
        t.merge(Area(0, 0, 1, 1));
        let old = t.clone();
        assert!(t.axis(col, 1, 4).is_err());
        assert_eq!(t, old);
        t.axis(col, 1, 0).unwrap();
        t.validate().unwrap();
    }
}
#[test]
fn border_segments_and_styles() {
    let mut t = Table::new(3, 4, 0, 5);
    let mut l = Line::new(5);
    l.trim = [1., 2.];
    t.h[1][1..3].fill(l);
    assert!(
        source(&t)
            .code
            .contains(r"\cmidrule[0.4pt](l{1mm}r{2mm}){2-3}")
    );
    t.h[1].fill(Line::new(0));
    let mut l = Line::new(7);
    l.color = [1, 2, 3];
    l.pt = 1.25;
    t.v[1][1] = l;
    assert!(source(&t).convert);
    assert!(source(&t).code.contains("dotted"));
    assert_eq!(t.env, 0);
    t.env = 6;
    let s = source(&t);
    assert!(!s.convert);
    assert!(
        s.code
            .contains("vline{2}={1}{2}{dotted,fg=ttx010203,wd=1.25pt}")
    );
    assert!(s.packages.contains("{HTML}{010203}"));
    t.h[0][0] = Line::new(8);
    assert!(source(&t).code.contains("hline{1}={2}{1}"));
}
#[test]
fn rich_content() {
    let mut t = Table::new(2, 2, 3, 1);
    let cell = t.cells.get_mut(&1).unwrap();
    for (k, text) in [
        (2, "x_1"),
        (3, r"\frac{1}{2}"),
        (4, "Hello\n  world"),
        (5, "one\ntwo"),
        (6, r"\emph{custom}"),
    ] {
        let mut b = Block::new(k);
        b.text = text.into();
        b.offset = [1., 2.];
        cell.blocks.push(b);
    }
    let s = source(&t);
    balanced(&s.document());
    for expected in [
        r"\(x_1\)",
        r"\displaystyle \frac{1}{2}",
        r"\begin{itemize}",
        r"\begin{enumerate}",
        r"\emph{custom}",
        r"\vspace*{4mm}",
    ] {
        assert!(s.code.contains(expected), "{expected}")
    }
    assert!(s.packages.contains("{amsmath}"));
    assert!(s.packages.contains("{enumitem}"));
}
#[test]
fn projects_and_assets() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let path = root.join("project.tabutex");
    let new = root.join("moved");
    let mut t = Table::new(2, 2, 6, 4);
    let mut b = Block::new(1);
    b.text = "picture.png".into();
    b.align = 5;
    t.cells.get_mut(&1).unwrap().blocks = vec![b];
    assert!(!latex::generate(&t, 2, root).warnings.is_empty());
    fs::write(root.join("picture.png"), b"fixture").unwrap();
    relocate(&mut t, root, &new, true).unwrap();
    assert_eq!(
        fs::read(new.join("assets/figure-1.png")).unwrap(),
        b"fixture"
    );
    let s = latex::generate(&t, 2, &new);
    assert!(s.warnings.is_empty());
    assert!(
        s.code
            .contains("\\includegraphics[width=20.00mm,keepaspectratio]")
    );
    assert!(s.code.contains("\\raggedleft"));
    write_json(&path, &t).unwrap();
    assert_eq!(read(&path).unwrap(), t);
    t.grid.clear();
    write_json(&path, &t).unwrap();
    assert!(read(&path).is_err());
}
#[test]
fn icon_and_profile() {
    assert_eq!(PROFILE, "https://github.com/matteofrongillo");
    for icon in [
        include_bytes!("../assets/github.svg").as_slice(),
        include_bytes!("../assets/tabutex.svg").as_slice(),
    ] {
        let img = svg(icon, 64).unwrap();
        assert!(img.pixels().any(|p| p.0[3] > 0));
    }
}
#[test]
fn interactive_grid() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.install(read(&PathBuf::from("examples/measurements.tabutex")).unwrap());
    app.recovery = false;
    app.prefs.autosave = false;
    app.zoom = 1.;
    app.snapshot = None;
    fn render(ctx: &Context, app: &mut App, events: Vec<Event>, size: Vec2) {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| app.frame(ctx),
        );
    }
    let size = vec2(1310., 820.);
    for _ in 0..4 {
        render(&ctx, &mut app, vec![], size)
    }
    let click = |p: Pos2, pressed| {
        vec![
            Event::PointerMoved(p),
            Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let p = pos2(450., 277.);
    render(&ctx, &mut app, click(p, true), size);
    render(&ctx, &mut app, click(p, false), size);
    assert_eq!(app.start, (1, 1));
    render(
        &ctx,
        &mut app,
        vec![Event::Paste("Hello & 25%".into())],
        size,
    );
    assert!(app.src().code.contains(r"Hello \& 25\%"));
    app.undo(false);
    assert!(!app.src().code.contains("Hello"));
    app.undo(true);
    assert!(app.src().code.contains("Hello"));
    let p = pos2(450., 258.);
    render(&ctx, &mut app, click(p, true), size);
    render(&ctx, &mut app, click(p, false), size);
    assert_eq!(app.edge, Some(Edge(true, 1, 1)));
    ctx.set_theme(ThemePreference::Dark);
    for i in 0..6 {
        app.tab = i;
        render(&ctx, &mut app, vec![], vec2(900., 620.));
    }
}
#[test]
fn demo_projects() {
    for name in [
        "measurements",
        "coloured",
        "equations",
        "inline-math",
        "studio-budget",
    ] {
        let t = read(&PathBuf::from(format!("examples/{name}.tabutex"))).unwrap();
        assert!(source(&t).warnings.is_empty());
    }
}
#[test]
fn settings_opens_profile() {
    fn locate(shapes: &[epaint::ClippedShape], label: &str) -> Option<Pos2> {
        shapes.iter().find_map(|s| {
            if let Shape::Text(t) = &s.shape
                && t.galley.text().contains(label)
            {
                Some(t.pos + t.galley.size() * 0.5)
            } else {
                None
            }
        })
    }
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.install(read(&PathBuf::from("examples/measurements.tabutex")).unwrap());
    app.recovery = false;
    let mut run = |events| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1310., 820.))),
                events,
                ..Default::default()
            },
            |ctx| app.frame(ctx),
        )
    };
    let click = |pos: Pos2, pressed| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    run(vec![]);
    let init = run(vec![]);
    let settings = locate(&init.shapes, "Settings").unwrap();
    run(click(settings, true));
    run(click(settings, false));
    run(vec![]);
    let menu = run(vec![]);
    let link = locate(&menu.shapes, "matteofrongillo").unwrap();
    run(click(link, true));
    let result = run(click(link, false));
    assert!(
        result
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,OutputCommand::OpenUrl(url) if url.url==PROFILE))
    );
}

#[test]
fn blank_multipage_title() {
    let t = Table::new(3, 2, 7, 2);
    let output = source(&t);
    assert!(!output.code.contains("caption=none"));
    assert!(output.code.contains("entry=none,label=none"));
}

struct Editor {
    ctx: Context,
    app: App,
    labels: Vec<(String, Pos2)>,
}
impl Editor {
    fn new() -> Self {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.install(read(&PathBuf::from("examples/measurements.tabutex")).unwrap());
        app.recovery = false;
        app.snapshot = None;
        let mut editor = Self {
            ctx,
            app,
            labels: vec![],
        };
        editor.idle();
        editor
    }
    fn frame(&mut self, events: Vec<Event>) {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1310., 820.))),
            events,
            ..Default::default()
        };
        self.app.grid_keys(&self.ctx, &mut input);
        let out = self.ctx.run(input, |ctx| self.app.frame(ctx));
        self.labels = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let Shape::Text(t) = &s.shape {
                    Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                } else {
                    None
                }
            })
            .collect();
    }
    fn idle(&mut self) {
        for _ in 0..4 {
            self.frame(vec![])
        }
    }
    fn click(&mut self, pos: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
        self.idle()
    }
    fn label(&self, name: &str) -> Pos2 {
        self.labels
            .iter()
            .rev()
            .find(|(s, _)| s == name)
            .unwrap_or_else(|| {
                panic!(
                    "Missing {name}: {:?}",
                    self.labels.iter().rev().take(24).collect::<Vec<_>>()
                )
            })
            .1
    }
    fn choose(&mut self, name: &str) {
        self.click(self.label(name), PointerButton::Primary)
    }
}
#[test]
fn cell_context_actions() {
    let mut ed = Editor::new();
    let cell = ed.label("25");
    ed.click(cell, PointerButton::Secondary);
    assert_eq!(ed.app.start, (1, 1));
    assert!(ed.app.context_at.is_some());
    ed.choose("Edit content");
    assert!(ed.app.inline);
    assert!(ed.app.context_at.is_none());
    ed.app.inline = false;
    ed.app.end = (1, 2);
    ed.click(ed.label("°C"), PointerButton::Secondary);
    ed.choose("Merge cells");
    assert_eq!(ed.app.t.grid[1][1], ed.app.t.grid[1][2]);
    ed.app.t.validate().unwrap();
}
#[test]
fn cell_context_insert() {
    let mut ed = Editor::new();
    ed.click(ed.label("Pressure"), PointerButton::Secondary);
    ed.choose("Insert");
    ed.choose("Inline math");
    assert_eq!(ed.app.t.cells[&ed.app.id()].blocks[1].kind, 2);
    assert!(ed.app.context_at.is_none());
}
#[test]
fn border_context_applies_to_target() {
    let mut ed = Editor::new();
    let p = ed.label("25") - vec2(0., 18.);
    ed.click(p, PointerButton::Secondary);
    assert_eq!(ed.app.edge, Some(Edge(true, 1, 1)));
    ed.choose("midrule");
    ed.choose("Dotted");
    assert_eq!(ed.app.t.h[1][1].kind, 7);
    assert_eq!(ed.app.t.h[1][0].kind, 3);
    assert!(ed.app.src().code.contains("dotted"));
    ed.choose("Full line");
    ed.choose("Apply");
    assert!(ed.app.t.h[1].iter().all(|l| l.kind == 7));
    assert!(ed.app.context_at.is_none());
    ed.click(pos2(350., 277.), PointerButton::Secondary);
    assert_eq!(ed.app.edge, Some(Edge(false, 1, 1)));
    ed.choose("None");
    ed.choose("Solid");
    assert!(ed.app.t.v.iter().all(|r| r[1].kind == 1));
    ed.choose("Solid");
    ed.choose("None");
    assert!(ed.app.t.v.iter().all(|r| r[1].kind == 0));
    ed.choose("None");
    ed.choose("Double");
    assert!(ed.app.t.v.iter().all(|r| r[1].kind == 8));
    ed.choose("Remove line");
    assert!(ed.app.t.v.iter().all(|r| r[1].kind == 0));
}

#[test]
fn header_context_actions() {
    let mut ed = Editor::new();
    ed.click(pos2(134., 279.), PointerButton::Secondary);
    assert_eq!(ed.app.header_axis, Some(false));
    ed.label("Add row above");
    ed.choose("Add row below");
    assert_eq!(ed.app.t.rows.len(), 6);
    assert_eq!(ed.app.start, (2, 0));
    ed.click(pos2(134., 315.), PointerButton::Secondary);
    ed.choose("Remove row");
    assert_eq!(ed.app.t.rows.len(), 5);
    ed.click(ed.label("B"), PointerButton::Secondary);
    assert_eq!(ed.app.header_axis, Some(true));
    ed.label("Add column left");
    ed.choose("Add column right");
    assert_eq!(ed.app.t.cols.len(), 4);
    ed.click(ed.label("C"), PointerButton::Secondary);
    ed.choose("Remove column");
    assert_eq!(ed.app.t.cols.len(), 3);
    ed.app.t.validate().unwrap();
}
#[test]
fn panel_drag_limits_preserve_the_grid() {
    let mut ed = Editor::new();
    ed.app.source = true;
    ed.app.props = true;
    ed.idle();
    let before = ed.app.t.clone();
    let rect = |ed: &Editor, name| {
        egui::containers::panel::PanelState::load(&ed.ctx, Id::new(name))
            .unwrap()
            .rect
    };
    let drag = |ed: &mut Editor, a, b| {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        ed.frame(vec![Event::PointerMoved(a), button(a, true)]);
        ed.frame(vec![Event::PointerMoved(b)]);
        ed.frame(vec![button(b, false)]);
        ed.idle();
    };
    for (name, delta, expected) in [
        ("source", vec2(650., 0.), 280.),
        ("required-packages", vec2(0., 90.), 105.),
        ("required-packages", vec2(0., -120.), 225.),
        ("source", vec2(-900., 0.), 910.),
        ("props", vec2(0., 160.), 105.),
        ("props", vec2(0., -150.), 255.),
    ] {
        let panel = rect(&ed, name);
        let a = if name == "source" {
            panel.left_center()
        } else {
            panel.center_top()
        };
        drag(&mut ed, a, a + delta);
        let panel = rect(&ed, name);
        let actual = if name == "source" {
            panel.width()
        } else {
            panel.height()
        };
        assert!(
            (actual - expected).abs() < 2.,
            "{name}: {actual} vs {expected}"
        );
    }
    assert_eq!(ed.app.t, before);
}
#[test]
fn drag_multiple_rows() {
    let mut ed = Editor::new();
    let p = pos2(134., 279.);
    let q = pos2(134., 316.);
    let event = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    };
    ed.frame(vec![Event::PointerMoved(p), event(p, true)]);
    ed.frame(vec![Event::PointerMoved(q)]);
    ed.frame(vec![event(q, false)]);
    assert_eq!(ed.app.header_range(false), (1, 2));
    ed.click(p, PointerButton::Secondary);
    ed.choose("Duplicate 2 rows");
    assert_eq!(ed.app.t.rows.len(), 7);
    assert_eq!(ed.app.header_range(false), (3, 4));
    for r in [1, 2] {
        let original = ed.app.t.grid[r][0];
        let copied = ed.app.t.grid[r + 2][0];
        assert_ne!(original, copied);
        assert_eq!(ed.app.t.cells[&original], ed.app.t.cells[&copied]);
    }
    ed.click(pos2(134., 352.), PointerButton::Secondary);
    ed.choose("Move up");
    assert_eq!(ed.app.header_range(false), (2, 3));
    ed.app.undo(false);
    assert_eq!(ed.app.t.rows.len(), 7);
    ed.app.undo(false);
    assert_eq!(ed.app.t.rows.len(), 5);
}
#[test]
fn ranges_preserve_spans() {
    for col in [true, false] {
        let mut t = Table::new(5, 5, 0, 1);
        t.merge(Area(1, 1, 2, 2));
        let id = t.id((1, 1));
        t.axis_range(col, 1, 2, 1).unwrap();
        let q = if col {
            Area(1, 3, 2, 4)
        } else {
            Area(3, 1, 4, 2)
        };
        let copy = t.id((q.0, q.1));
        assert_ne!(id, copy);
        assert_eq!(t.spans()[&copy], q);
        t.axis_range(col, 3, 4, 4).unwrap();
        t.axis_range(col, 4, 5, 2).unwrap();
        t.axis_range(col, 1, 2, 0).unwrap();
        t.axis_range(col, 1, 2, 2).unwrap();
        assert_eq!(t.spans()[&id], Area(1, 1, 2, 2));
        t.axis_range(col, 1, 2, 5).unwrap();
        assert!(t.axis_range(col, 0, 6, 2).is_err());
        t.validate().unwrap();
    }
}
#[test]
fn zoom_only_changes_canvas() {
    let mut ed = Editor::new();
    let wheel = |y, modifiers| Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0., y),
        modifiers,
    };
    let p = pos2(450., 277.);
    ed.frame(vec![Event::PointerMoved(p), wheel(1., Modifiers::NONE)]);
    ed.idle();
    assert_eq!(ed.app.zoom, 1.);
    ed.frame(vec![wheel(1., Modifiers::CTRL)]);
    ed.idle();
    let bigger = ed.app.zoom;
    assert!(bigger > 1.);
    ed.frame(vec![wheel(-2., Modifiers::CTRL)]);
    ed.idle();
    assert!(ed.app.zoom < bigger);
    assert_eq!(ed.ctx.zoom_factor(), 1.);
    assert_eq!(ed.app.saved, ed.app.t);
}
#[test]
fn math_input_wrappers() {
    let ctx = Context::default();
    let mut cache = math::Cache::default();
    let mut t = Table::new(1, 1, 1, 0);
    for (kind, text) in [
        (2, r"a\cdot b"),
        (3, r"$$a\cdot b$$"),
        (2, r"\(a\cdot b\)"),
        (3, r"\begin{equation}a\cdot b\end{equation}"),
        (6, r"\begin{math}a\cdot b\end{math}"),
        (6, r"\begin{equation*}a\cdot b\end{equation*}"),
    ] {
        let mut b = Block::new(kind);
        b.text = text.into();
        assert!(cache.preview(&ctx, &b, Color32::BLACK).is_some());
        t.cells.get_mut(&1).unwrap().blocks = vec![b];
        let s = source(&t);
        assert_eq!(s.code.matches(r"a\cdot b").count(), 1);
        assert!(!s.code.contains(r"\(\("));
        assert!(s.packages.contains("amsmath"));
        if kind == 6 {
            assert!(s.code.contains(text))
        }
    }
    let mut b = Block::new(2);
    b.text = r"\frac{".into();
    assert!(cache.preview(&ctx, &b, Color32::BLACK).is_none());
}

#[test]
fn resize_selected_headers() {
    for col in [true, false] {
        let mut ed = Editor::new();
        ed.app.select_headers(col, 0, 1);
        ed.click(
            if col { ed.label("B") } else { pos2(134., 279.) },
            PointerButton::Secondary,
        );
        let name = if col { "Width" } else { "Height" };
        let p = ed
            .labels
            .iter()
            .find(|(text, _)| text.starts_with(name))
            .unwrap()
            .1;
        let q = p + vec2(35., 0.);
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        ed.frame(vec![Event::PointerMoved(p), press(p, true)]);
        ed.frame(vec![Event::PointerMoved(q)]);
        ed.frame(vec![press(q, false)]);
        let values = if col {
            ed.app.t.cols.clone()
        } else {
            ed.app.t.rows.iter().map(|r| r.height).collect()
        };
        assert!(values[0] > values[2], "{values:?}");
        assert_eq!(values[0], values[1]);
        assert_eq!(ed.app.t.base_width(), ed.app.t.width);
        assert!(
            ed.app
                .src()
                .code
                .contains(&format!("{:.2}mm", values[0] - if col { 4. } else { 3. }))
        );
    }
}

#[test]
fn mixed_text_export() {
    let mut t = Table::new(1, 1, 1, 0);
    let example = r"The temperature is $T = 25,^{\circ}\mathrm{C}$";
    t.cells.get_mut(&1).unwrap().blocks[0].bold = false;
    t.cells.get_mut(&1).unwrap().blocks[0].text = example.into();
    let out = source(&t);
    assert_eq!(&out.code[out.marks[&1].clone()], example);
    assert!(out.packages.contains("{amsmath}"));
    let b = &mut t.cells.get_mut(&1).unwrap().blocks[0];
    b.text = r"Été & 50%: $x_i$ plus \(y^2\) costs \$3. Unfinished $".into();
    b.italic = true;
    assert!(
        source(&t)
            .code
            .contains(r"Été \& 50\%: $x_i$ plus \(y^2\) costs \$3. Unfinished \$")
    );
}

fn tab_event(back: bool) -> Event {
    Event::Key {
        key: Key::Tab,
        physical_key: Some(Key::Tab),
        pressed: true,
        repeat: false,
        modifiers: if back {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        },
    }
}
#[test]
fn tab_navigation_skips_spans_and_keeps_edits() {
    let mut ed = Editor::new();
    ed.app.t.merge(Area(0, 0, 0, 1));
    ed.frame(vec![tab_event(false)]);
    assert_eq!(ed.app.start, (0, 2));
    ed.frame(vec![tab_event(false)]);
    assert_eq!(ed.app.start, (1, 0));
    ed.frame(vec![tab_event(true)]);
    assert_eq!(ed.app.start, (0, 2));
    ed.app.inline = true;
    ed.app.focus = true;
    ed.idle();
    ed.frame(vec![tab_event(true)]);
    ed.idle();
    assert!(ed.app.inline);
    assert_eq!(ed.app.start, (0, 0));
    ed.frame(vec![tab_event(true)]);
    assert_eq!(ed.app.start, (0, 0));
    assert_eq!(ed.app.t.rows.len(), 5);
}
#[test]
fn editing_keeps_inline_math_visible() {
    let mut ed = Editor::new();
    let text = r"Heat $Q = m \cdot c_p$";
    for kind in [0, 2, 3, 6] {
        let id = ed.app.id();
        let b = &mut ed.app.t.cells.get_mut(&id).unwrap().blocks[0];
        b.kind = kind;
        b.text = text.into();
        ed.app.inline = true;
        ed.app.focus = true;
        ed.idle();
        assert!(ed.app.src().code.contains(text));
        assert!(ed.labels.iter().any(|(s, _)| s == "Heat"));
        assert!(ed.labels.iter().any(|(s, _)| s == text));
    }
}
#[test]
fn zoom_handles_fractional_wheels_and_modifier_state() {
    let mut ed = Editor::new();
    ed.frame(vec![Event::PointerMoved(pos2(450., 277.))]);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1310., 820.))),
        events: vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., 40.),
            modifiers: Modifiers::NONE,
        }],
        modifiers: Modifiers::CTRL,
        ..Default::default()
    };
    let _ = ed.ctx.run(input, |ctx| ed.app.frame(ctx));
    ed.idle();
    assert!((ed.app.zoom - 1.1).abs() < 0.001);
}

#[test]
fn startup_creates_blank_table_or_opens_project() {
    let ctx = Context::default();
    let mut editor = Editor {
        app: App::new(&ctx),
        ctx,
        labels: vec![],
    };
    editor.idle();
    editor.label("Open project…");
    editor.app.options = [5, 2, 0, 2];
    editor.choose("Create table");
    assert!(!editor.app.startup);
    assert_eq!(editor.app.t.cells.len(), 10);
    assert!(editor.app.undo.is_empty());
    let mut app = App::new(&editor.ctx);
    app.load("examples/inline-math.tabutex".into());
    assert!(!app.startup && app.path.is_some());
}

#[test]
fn middle_pan_moves_only_canvas() {
    let mut ed = Editor::new();
    ed.app.zoom = 3.;
    ed.idle();
    let p = ed.label("25");
    let q = p - vec2(30., 20.);
    let origin = pos2(450., 277.);
    let event = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Middle,
        modifiers: Modifiers::NONE,
    };
    ed.frame(vec![Event::PointerMoved(origin), event(origin, true)]);
    ed.frame(vec![Event::PointerMoved(origin + (q - p))]);
    ed.frame(vec![event(origin + (q - p), false)]);
    ed.frame(vec![Event::PointerMoved(p)]);
    ed.idle();
    assert!(
        ed.label("25").distance(q) < 2.,
        "{p:?} {:?}",
        ed.label("25")
    );
    assert_eq!(ed.app.start, (0, 0));
    assert_eq!(ed.app.saved, ed.app.t);
}

#[test]
fn placement_updates_wrapper_and_packages() {
    for env in 0..ENVS.len() {
        let mut t = Table::new(2, 2, env, 0);
        assert_eq!(t.placement, "H");
        if matches!(env, 4 | 7) {
            assert!(t.float_placement().is_none());
            assert!(!source(&t).packages.contains("{float}"));
            continue;
        }
        let wrapper = if env == 5 { "table*" } else { "table" };
        for v in t.clone().placement_options() {
            t.set_placement(v);
            t.validate().unwrap();
            let s = source(&t);
            assert_eq!(s.packages.contains("{float}"), v == "H");
            if v.is_empty() {
                assert!(!s.code.contains(r"\begin{table}"));
            } else {
                assert!(s.code.starts_with(&format!(r"\begin{{{wrapper}}}[{v}]")));
            }
        }
    }
}

#[test]
fn placement_dropdown_updates_live_code() {
    let mut ed = Editor::new();
    ed.app.tab = 4;
    ed.idle();
    ed.choose("H");
    ed.choose("ht");
    assert!(ed.app.src().code.starts_with(r"\begin{table}[ht]"));
    assert!(!ed.app.src().packages.contains("{float}"));
    ed.choose("ht");
    ed.choose("H");
    assert!(ed.app.src().code.starts_with(r"\begin{table}[H]"));
    assert!(ed.app.src().packages.contains("{float}"));
}

#[test]
fn floating_tabularx_without_caption() {
    let mut t = Table::new(3, 2, 8, 0);
    t.resize(123.);
    t.validate().unwrap();
    let src = source(&t);
    assert!(src.code.starts_with(r"\begin{table}[H]"));
    assert!(src.code.contains(r"\begin{tabularx}{123.00mm}"));
    assert!(src.code.contains(r"\arraybackslash}X"));
    assert!(src.code.trim_end().ends_with(r"\end{table}"));
    assert!(src.packages.contains(r"\usepackage{tabularx}"));
    assert!(src.packages.contains(r"\usepackage{float}"));
    t.set_placement("!ht");
    let saved = serde_json::to_string(&t).unwrap();
    let loaded: Table = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, t);
    assert!(source(&loaded).code.starts_with(r"\begin{table}[!ht]"));
    t.env = 3;
    assert!(!source(&t).code.contains(r"\begin{table}"));
}

#[test]
fn floating_tabularx_in_table_menu() {
    let mut ed = Editor::new();
    ed.app.tab = 4;
    ed.app.t.caption.clear();
    ed.idle();
    let menu = ed
        .labels
        .iter()
        .find(|(text, _)| text == "table + tabular")
        .unwrap()
        .1;
    ed.click(menu, PointerButton::Primary);
    ed.choose("table + tabularx");
    assert_eq!(ed.app.t.env, 8);
    assert!(ed.app.src().code.contains(r"\begin{tabularx}"));
}

#[test]
fn corner_selects_all_cells_including_merges() {
    let mut ed = Editor::new();
    ed.app.t.merge(Area(1, 0, 2, 1));
    ed.app.select_headers(true, 2, 2);
    ed.idle();
    let before = ed.app.t.clone();
    let corner = pos2(ed.label("1").x, ed.label("A").y);
    ed.click(corner, PointerButton::Primary);
    assert_eq!(ed.app.area(), Area(0, 0, 4, 2));
    assert!(ed.app.header_axis.is_none());
    assert_eq!(ed.app.t, before);
}

#[test]
fn colour_tabs_and_fill_swatch() {
    let mut ed = Editor::new();
    ed.click(ed.label("Fill") + vec2(32., 0.), PointerButton::Primary);
    ed.choose("Spectrum");
    ed.choose("Colours");
    let tab = ed.label("Colours");
    ed.click(tab + vec2(0., 36.), PointerButton::Primary);
    assert_ne!(ed.app.t.cells[&ed.app.id()].bg, WHITE);
}
