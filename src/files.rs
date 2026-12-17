use crate::{latex, model::*};
use anyhow::{Context, Result, ensure};
use lopdf::{Document, Object};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub theme: usize,
    pub guides: bool,
    pub adaptive: bool,
    pub indent: usize,
    pub dpi: u32,
    pub recent: Vec<PathBuf>,
    pub zoom: f32,
    pub autosave: bool,
    pub numbers: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme: 0,
            guides: true,
            adaptive: false,
            indent: 2,
            dpi: 300,
            recent: vec![],
            zoom: 1.,
            autosave: true,
            numbers: true,
        }
    }
}
pub fn config(name: &str) -> PathBuf {
    directories::ProjectDirs::from("org", "matteofrongillo", "TabuTeX")
        .map(|d| d.config_dir().join(name))
        .unwrap_or_else(|| PathBuf::from(name))
}
pub fn base(path: &Option<PathBuf>) -> PathBuf {
    path.as_ref()
        .and_then(|p| p.parent())
        .map(Path::to_owned)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().context("No parent folder")?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
pub fn write_json(path: &Path, data: &impl Serialize) -> Result<()> {
    atomic(path, &serde_json::to_vec_pretty(data)?)
}
pub fn read(path: &Path) -> Result<Table> {
    let t: Table = serde_json::from_slice(&fs::read(path)?)?;
    t.validate()?;
    Ok(t)
}
pub fn relocate(t: &mut Table, old: &Path, new: &Path, collect: bool) -> Result<()> {
    let mut i = 0;
    for b in t
        .cells
        .values_mut()
        .flat_map(|c| &mut c.blocks)
        .filter(|b| b.kind == 1 && !b.text.is_empty())
    {
        let from = old.join(&b.text);
        if collect {
            let assets = new.join("assets");
            fs::create_dir_all(&assets)?;
            let ext = from.extension().and_then(|v| v.to_str()).unwrap_or("png");
            let dest = loop {
                i += 1;
                let p = assets.join(format!("figure-{i}.{ext}"));
                if !p.exists() {
                    break p;
                }
            };
            fs::copy(&from, &dest).with_context(|| format!("Cannot copy {}", from.display()))?;
            b.text = dest.strip_prefix(new)?.to_string_lossy().into_owned();
        } else {
            b.text = pathdiff::diff_paths(&from, new)
                .unwrap_or(from)
                .to_string_lossy()
                .into_owned();
        }
    }
    Ok(())
}
pub fn svg(bytes: &[u8], width: u32) -> Result<image::RgbaImage> {
    let tree = resvg::usvg::Tree::from_data(bytes, &Default::default())?;
    let scale = width as f32 / tree.size().width();
    let height = (tree.size().height() * scale).ceil() as u32;
    ensure!(height <= 8192, "SVG too tall");
    let mut pix = resvg::tiny_skia::Pixmap::new(width, height).context("Invalid SVG size")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    Ok(image::load_from_memory(&pix.encode_png()?)?.to_rgba8())
}
pub fn preview(path: &Path) -> Result<image::RgbaImage> {
    if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("svg"))
    {
        return svg(&fs::read(path)?, 1024);
    }
    Ok(image::open(path)?.thumbnail(1200, 1200).into_rgba8())
}
fn run(command: &mut Command) -> Result<()> {
    let out = command
        .output()
        .with_context(|| format!("Cannot start {:?}", command.get_program()))?;
    ensure!(
        out.status.success(),
        "{:?} failed\n{}\n{}",
        command.get_program(),
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Ok(())
}
fn tectonic(dir: &Path) -> Command {
    let mut cmd = Command::new("tectonic");
    cmd.current_dir(dir)
        .args(["--untrusted", "--outdir", ".", "table.tex"]);
    cmd
}
fn cairo(dir: &Path, pdf: &str, ext: &str, page: u32, dpi: u32, name: &Path) -> Command {
    let mut cmd = Command::new("pdftocairo");
    cmd.current_dir(dir).args([
        &format!("-{ext}"),
        "-f",
        &page.to_string(),
        "-l",
        &page.to_string(),
    ]);
    if ext == "png" {
        cmd.args(["-singlefile", "-r", &dpi.to_string()]);
    }
    cmd.arg(pdf).arg(name);
    cmd
}
fn bounds(img: &image::RgbImage) -> Option<[f32; 4]> {
    let (w, h) = img.dimensions();
    let (mut l, mut r, mut t, mut b) = (w, 0, h, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0.iter().any(|&v| v < 254) {
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y)
        }
    }
    (l <= r).then(|| {
        [
            l.saturating_sub(3) as f32,
            h.saturating_sub(b + 4) as f32,
            (r + 4).min(w) as f32,
            (h - t + 3).min(h) as f32,
        ]
    })
}
pub fn export(mut table: Table, root: PathBuf, dest: PathBuf, dpi: u32) -> Result<String> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    relocate(&mut table, &root, dir, true)?;
    for b in table
        .cells
        .values_mut()
        .flat_map(|c| &mut c.blocks)
        .filter(|b| b.kind == 1)
    {
        if b.text.to_lowercase().ends_with(".svg") {
            let p = dir.join(&b.text);
            svg(&fs::read(p)?, 3000)?.save(dir.join(&b.text).with_extension("png"))?;
            b.text = Path::new(&b.text)
                .with_extension("png")
                .to_string_lossy()
                .into_owned();
        }
    }
    let source = latex::generate(&table, 2, dir);
    ensure!(source.warnings.is_empty(), "{}", source.warnings.join("\n"));
    fs::write(dir.join("table.tex"), source.document())?;
    run(&mut tectonic(dir))?;
    convert(dir, dest, dpi)
}
fn convert(dir: &Path, dest: PathBuf, dpi: u32) -> Result<String> {
    let mut pdf = Document::load(dir.join("table.pdf"))?;
    let pages = pdf.get_pages();
    ensure!(!pages.is_empty(), "No pages generated");
    for (&page, &id) in &pages {
        run(&mut cairo(
            dir,
            "table.pdf",
            "png",
            page,
            72,
            Path::new("scan"),
        ))?;
        let img = image::open(dir.join("scan.png"))?.to_rgb8();
        if let Some(rect) = bounds(&img) {
            let bbox = Object::Array(rect.into_iter().map(Object::Real).collect());
            let obj = pdf.get_object_mut(id)?.as_dict_mut()?;
            obj.set("MediaBox", bbox.clone());
            obj.set("CropBox", bbox);
        }
    }
    let cropped = dir.join("cropped.pdf");
    pdf.save(&cropped)?;
    let ext = dest
        .extension()
        .context("Missing extension")?
        .to_string_lossy()
        .to_lowercase();
    if ext == "pdf" {
        atomic(&dest, &fs::read(cropped)?)?
    } else {
        ensure!(matches!(ext.as_str(), "svg" | "png"), "Unknown format");
        let mut outputs = vec![];
        for &page in pages.keys() {
            let target = if pages.len() == 1 {
                dest.clone()
            } else {
                dest.with_file_name(format!(
                    "{}-{page}.{ext}",
                    dest.file_stem().unwrap().to_string_lossy()
                ))
            };
            ensure!(
                pages.len() == 1 || !target.exists(),
                "{} already exists",
                target.display()
            );
            let name = format!("page-{page}");
            let file = format!("{name}.{ext}");
            run(&mut cairo(
                dir,
                "cropped.pdf",
                &ext,
                page,
                dpi,
                Path::new(if ext == "png" { &name } else { &file }),
            ))?;
            outputs.push((target, dir.join(file)));
        }
        for (path, file) in outputs {
            atomic(&path, &fs::read(file)?)?
        }
    }
    Ok(format!(
        "Exported {} page(s) to {}",
        pages.len(),
        dest.display()
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands() {
        let tmp = tempfile::tempdir().unwrap();
        let cmd = tectonic(tmp.path());
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            ["--untrusted", "--outdir", ".", "table.tex"]
        );
        assert_eq!(
            cairo(tmp.path(), "x.pdf", "png", 2, 150, Path::new("p"))
                .get_args()
                .collect::<Vec<_>>(),
            [
                "-png",
                "-f",
                "2",
                "-l",
                "2",
                "-singlefile",
                "-r",
                "150",
                "x.pdf",
                "p"
            ]
        );
        assert!(run(&mut Command::new("false")).is_err());
    }
    #[test]
    fn crop() {
        let mut img = image::RgbImage::from_pixel(100, 80, image::Rgb(WHITE));
        assert!(bounds(&img).is_none());
        img.put_pixel(20, 30, image::Rgb([0; 3]));
        assert_eq!(bounds(&img), Some([17., 46., 24., 53.]));
    }
    #[test]
    fn poppler_pipeline() -> Result<()> {
        if Command::new("pdftocairo").arg("-v").output().is_err() {
            return Ok(());
        }
        use lopdf::{Stream, dictionary};
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut pdf = Document::with_version("1.5");
        let pages = pdf.new_object_id();
        let mut kids = vec![];
        for w in [80, 110] {
            let content = pdf.add_object(Stream::new(
                dictionary! {},
                format!("0 0.4 0.4 rg 40 60 {w} 30 re f").into_bytes(),
            ));
            let id=pdf.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),200.into(),200.into()],"Resources"=>dictionary!{},"Contents"=>content});
            kids.push(id.into());
        }
        pdf.objects.insert(
            pages,
            dictionary! {"Type"=>"Pages","Count"=>2,"Kids"=>kids}.into(),
        );
        let catalog = pdf.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
        pdf.trailer.set("Root", catalog);
        pdf.save(root.join("table.pdf"))?;
        for ext in ["pdf", "png", "svg"] {
            convert(root, root.join(format!("out.{ext}")), 72)?;
        }
        assert_eq!(Document::load(root.join("out.pdf"))?.get_pages().len(), 2);
        for (page, width) in [(1, 86), (2, 116)] {
            let img = image::open(root.join(format!("out-{page}.png")))?.to_rgb8();
            assert_eq!(img.dimensions(), (width, 36));
            assert_eq!(img.get_pixel(10, 10).0, [0, 102, 102]);
            let vector = svg(&fs::read(root.join(format!("out-{page}.svg")))?, width)?;
            assert_eq!(vector.get_pixel(10, 10).0, [0, 102, 102, 255]);
        }
        Ok(())
    }
}
