//! Local, cached math previews. Editing always operates on the original source.
use crate::{model::Block, texture};
use eframe::egui::{Color32, Context, TextureHandle};
use latex_rust::{Dim, MathFont, MathStyle, PngOptions};
use std::collections::HashMap;

pub const PIXELS_PER_EM: f32 = 48.;

pub fn expression(b: &Block) -> Option<(&str, bool)> {
    if !matches!(b.kind, 2 | 3 | 6) {
        return None;
    }
    let source = b.text.trim();
    for (left, right, display) in [
        (r"\begin{equation}", r"\end{equation}", true),
        (r"\begin{equation*}", r"\end{equation*}", true),
        (r"\begin{displaymath}", r"\end{displaymath}", true),
        (r"\begin{math}", r"\end{math}", false),
        (r"\[", r"\]", true),
        (r"\(", r"\)", false),
        ("$$", "$$", true),
        ("$", "$", false),
    ] {
        if let Some(inner) = source
            .strip_prefix(left)
            .and_then(|s| s.strip_suffix(right))
        {
            return Some((inner.trim(), display || b.kind == 3));
        }
    }
    (b.kind != 6).then_some((source, b.kind == 3))
}

pub struct Formula {
    pub texture: TextureHandle,
    pub ascent: f32, // distance from the bitmap top to the math baseline, in em
}
#[derive(Default)]
pub struct Cache {
    font: Option<MathFont>,
    entries: HashMap<(String, bool, Color32), Option<Formula>>,
}
impl Cache {
    pub fn begin_frame(&mut self) {
        if self.entries.len() > 256 {
            self.entries.clear()
        }
    }
    pub fn preview(&mut self, ctx: &Context, b: &Block, ink: Color32) -> Option<&TextureHandle> {
        let (expr, display) = expression(b)?;
        Some(&self.formula(ctx, expr, display, ink)?.texture)
    }
    pub fn formula(
        &mut self,
        ctx: &Context,
        expr: &str,
        display: bool,
        ink: Color32,
    ) -> Option<&Formula> {
        if expr.is_empty() || expr.len() > 4096 {
            return None;
        }
        self.entries
            .entry((expr.into(), display, ink))
            .or_insert_with(|| {
                if self.font.is_none() {
                    self.font = MathFont::stix_two_math().ok()
                }
                let font = self.font.as_ref()?;
                let (img, ascent) = render(font, expr, display, ink)?;
                Some(Formula {
                    texture: texture(ctx, "formula", img),
                    ascent,
                })
            })
            .as_ref()
    }
}

fn render(
    font: &MathFont,
    expr: &str,
    display: bool,
    ink: Color32,
) -> Option<(image::RgbaImage, f32)> {
    let ast = latex_rust::parse(expr).ok()?;
    let style = if display {
        MathStyle::Display
    } else {
        MathStyle::Text
    };
    let layout = latex_rust::layout(&ast, font, style).ok()?;
    // Limit allocation before rasterizing user-supplied dimensions.
    let em = Dim::from_i64(PIXELS_PER_EM as i64);
    let w = (&layout.width * &em).ceil_to_u32().ok()?;
    let h = ((&layout.height + &layout.depth) * &em)
        .ceil_to_u32()
        .ok()?;
    if w > 4096 || h > 2048 || w * h > 1_500_000 {
        return None;
    }
    let options = PngOptions {
        dpi: Dim::from_i64(288),
        color: latex_rust::Color::rgb(ink.r(), ink.g(), ink.b()),
        display,
        ..Default::default()
    };
    let bytes = latex_rust::render_png(&layout, font, &options).ok()?;
    Some((
        image::load_from_memory(&bytes).ok()?.into_rgba8(),
        f32::from_bits(layout.height.to_ieee32_bits()),
    ))
}

#[test]
fn dot_is_visible() {
    let font = MathFont::stix_two_math().unwrap();
    for expr in [
        r"\cdot",
        r"a\cdot b",
        r"\frac{m\cdot c_p}{\Delta T}",
        r"\sqrt{x^2+y^2}",
    ] {
        let (img, _) = render(&font, expr, false, Color32::BLACK).unwrap();
        assert!(img.pixels().any(|p| p[3] > 100), "{expr}");
    }
}
