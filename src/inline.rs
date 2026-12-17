//! Shared parsing for ordinary text cells and the native LaTeX generator.
use crate::{math, model::Block};
use eframe::egui::*;
use std::sync::Arc;

#[derive(Debug, PartialEq)]
pub enum Part<'a> {
    Text(&'a str),
    Math { source: &'a str, body: &'a str },
}

// Only recognize complete inline expressions. Keep unmatched delimiters literal
// while the user is typing, and don't reinterpret display-math delimiters.
pub fn parse(text: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let (mut start, mut i) = (0, 0);
    let mut open: Option<(usize, usize, &str)> = None;
    while i < text.len() {
        let s = &text[i..];
        if s.starts_with('\n') {
            open = None;
        }
        if s.starts_with(r"\$") || s.starts_with(r"\\") {
            i += 2;
            continue;
        }
        if s.starts_with("$$") && open.is_none() {
            i += 2;
            continue;
        }
        if let Some((left, body_start, end)) = open {
            if s.starts_with(end) {
                let body = &text[body_start..i];
                i += end.len();
                if !body.trim().is_empty() {
                    if start < left {
                        parts.push(Part::Text(&text[start..left]));
                    }
                    parts.push(Part::Math {
                        source: &text[left..i],
                        body,
                    });
                    start = i;
                }
                open = None;
                continue;
            }
        } else if s.starts_with('$') {
            open = Some((i, i + 1, "$"));
            i += 1;
            continue;
        } else if s.starts_with(r"\(") {
            open = Some((i, i + 2, r"\)"));
            i += 2;
            continue;
        }
        i += s.chars().next().unwrap().len_utf8();
    }
    if start < text.len() {
        parts.push(Part::Text(&text[start..]))
    }
    parts
}

enum Content {
    Text(Arc<Galley>),
    Math(TextureId),
}
struct Piece {
    content: Content,
    rect: Rect,
    ascent: f32,
}
pub struct Layout {
    pieces: Vec<Piece>,
    lines: Vec<(std::ops::Range<usize>, f32, f32)>,
    pub size: Vec2,
}
impl Layout {
    pub fn paint(&self, p: &Painter, origin: Pos2, ink: Color32, b: &Block) {
        for (range, width, baseline) in &self.lines {
            let offset = origin + vec2((self.size.x - width) * (b.align % 3) as f32 / 2., 0.);
            if b.underline {
                p.hline(
                    offset.x..=offset.x + width,
                    offset.y + baseline + 1.,
                    (1., ink),
                );
            }
            for piece in &self.pieces[range.clone()] {
                let rect = piece.rect.translate(offset.to_vec2());
                match &piece.content {
                    Content::Text(text) => {
                        p.galley(rect.min, text.clone(), ink);
                    }
                    Content::Math(id) => {
                        p.image(
                            *id,
                            rect,
                            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                }
            }
        }
    }
}

fn text_piece(p: &Painter, text: &str, font: &FontId, ink: Color32) -> Piece {
    let job = text::LayoutJob::single_section(
        text.into(),
        TextFormat {
            font_id: font.clone(),
            color: ink,

            ..Default::default()
        },
    );
    let g = p.layout_job(job);
    let ascent = g
        .rows
        .first()
        .and_then(|r| r.glyphs.first().map(|v| v.pos.y + r.pos.y))
        .unwrap_or(font.size);
    Piece {
        rect: Rect::from_min_size(Pos2::ZERO, g.size()),
        ascent,
        content: Content::Text(g),
    }
}

#[derive(Default)]
struct Line {
    start: usize,
    width: f32,
    space: f32,
    ascent: f32,
    descent: f32,
}
impl Line {
    fn finish(&mut self, out: &mut Layout, em: f32) {
        let y = out.size.y + self.ascent;
        for piece in &mut out.pieces[self.start..] {
            piece.rect = piece.rect.translate(vec2(0., y - piece.ascent));
        }
        out.lines
            .push((self.start..out.pieces.len(), self.width, y));
        out.size.x = out.size.x.max(self.width);
        out.size.y += (self.ascent + self.descent).max(em * 1.15);
        *self = Self {
            start: out.pieces.len(),
            ..Default::default()
        };
    }
    fn push(&mut self, out: &mut Layout, mut piece: Piece, width: f32, em: f32) {
        if self.width > 0. && self.width + self.space + piece.rect.width() > width + 0.01 {
            self.finish(out, em);
        }
        self.width += self.space;
        self.space = 0.;
        piece.rect = piece.rect.translate(vec2(self.width, 0.));
        self.width += piece.rect.width();
        self.ascent = self.ascent.max(piece.ascent);
        self.descent = self.descent.max(piece.rect.height() - piece.ascent);
        out.pieces.push(piece);
    }
}

/// A sentence pasted into a math block already carries its own delimiters.
pub fn mixed_sentence(b: &Block) -> bool {
    if !matches!(b.kind, 2 | 3 | 6) || (!b.text.contains('$') && !b.text.contains(r"\(")) {
        return false;
    }
    let parts = parse(b.text.trim());
    parts.len() > 1 && parts.iter().any(|p| matches!(p, Part::Math { .. }))
}

pub fn layout(
    p: &Painter,
    cache: &mut math::Cache,
    b: &Block,
    font: &FontId,
    ink: Color32,
    width: f32,
) -> Option<Layout> {
    if (b.kind != 0 && !mixed_sentence(b)) || (!b.text.contains('$') && !b.text.contains(r"\(")) {
        return None;
    }
    let parts = parse(&b.text);
    if !parts.iter().any(|v| matches!(v, Part::Math { .. })) {
        return None;
    }
    let mut out = Layout {
        pieces: vec![],
        lines: vec![],
        size: Vec2::ZERO,
    };
    let mut line = Line::default();
    let em = font.size;
    let space = text_piece(p, " ", font, ink).rect.width();
    for part in parts {
        let literal = match part {
            Part::Math { body, source } => {
                if let Some(formula) = cache.formula(p.ctx(), body.trim(), false, ink) {
                    let natural = formula.texture.size_vec2() * (em / math::PIXELS_PER_EM);
                    let scale = (width / natural.x).min(1.);
                    let piece = Piece {
                        content: Content::Math(formula.texture.id()),
                        rect: Rect::from_min_size(Pos2::ZERO, natural * scale),
                        ascent: formula.ascent * em * scale,
                    };
                    line.push(&mut out, piece, width, em);
                    continue;
                }
                source
            }
            Part::Text(text) => text,
        };
        let literal = literal.replace(r"\$", "$");
        for token in literal.split_inclusive(char::is_whitespace) {
            let word = token.trim_end();
            if !word.is_empty() {
                let piece = text_piece(p, word, font, ink);
                if piece.rect.width() > width {
                    for ch in word.chars() {
                        line.push(
                            &mut out,
                            text_piece(p, &ch.to_string(), font, ink),
                            width,
                            em,
                        );
                    }
                } else {
                    line.push(&mut out, piece, width, em);
                }
            }
            if token.ends_with('\n') {
                line.finish(&mut out, em)
            } else if token != word {
                line.space += space;
            }
        }
    }
    line.finish(&mut out, em);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimiters_and_escapes() {
        use Part::*;
        assert_eq!(
            parse(r"Cost \$2 and $x$ plus \(y_2\)."),
            vec![
                Text(r"Cost \$2 and "),
                Math {
                    source: "$x$",
                    body: "x"
                },
                Text(" plus "),
                Math {
                    source: r"\(y_2\)",
                    body: "y_2"
                },
                Text(".")
            ]
        );
        for literal in ["unfinished $x", "$$x$$", r"Only \$5", "before $\nafter $"] {
            assert_eq!(parse(literal), vec![Text(literal)]);
        }
    }

    #[test]
    fn baseline_and_wrap() {
        let ctx = Context::default();
        let mut cache = math::Cache::default();
        let mut b = Block::new(0);
        b.text = r"The temperature is $T = 25,^{\circ}\mathrm{C}$".into();
        let _ = ctx.run(Default::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let font = FontId::proportional(15.);
                let mut preview = |b: &Block, w| {
                    layout(ui.painter(), &mut cache, b, &font, Color32::BLACK, w).unwrap()
                };
                let wide = preview(&b, 500.);
                assert_eq!(wide.lines.len(), 1);
                assert!(matches!(
                    wide.pieces.last().unwrap().content,
                    Content::Math(_)
                ));
                for p in &wide.pieces {
                    assert!((p.rect.top() + p.ascent - wide.lines[0].2).abs() < 0.01);
                }
                let narrow = preview(&b, 100.);
                assert!(narrow.lines.len() > 1);
                assert!(narrow.size.x <= 100.01);
                let mut invalid = b.clone();
                invalid.text = r"Input $\frac{$".into();
                assert!(
                    preview(&invalid, 500.)
                        .pieces
                        .iter()
                        .all(|p| matches!(p.content, Content::Text(_)))
                );
            });
        });
    }
}
