use crate::model::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

#[derive(Default)]
pub struct Source {
    pub code: String,
    pub packages: String,
    pub warnings: Vec<String>,
    pub marks: BTreeMap<u64, std::ops::Range<usize>>,
    pub convert: bool,
    page_width: f32,
}
impl Source {
    pub fn document(&self) -> String {
        format!(
            "\\documentclass{{article}}\n\\usepackage[paperwidth={:.1}mm,paperheight=297mm,margin=12mm]{{geometry}}\n{}\\pagestyle{{empty}}\n\\begin{{document}}\n{}\\end{{document}}\n",
            self.page_width, self.packages, self.code
        )
    }
}
fn escape(text: &str) -> String {
    let mut s = String::new();
    for c in text.chars() {
        match c {
            '#' | '$' | '%' | '&' | '_' | '{' | '}' => {
                s.push('\\');
                s.push(c)
            }
            '\\' => s.push_str("\\textbackslash{}"),
            '^' => s.push_str("\\textasciicircum{}"),
            '~' => s.push_str("\\textasciitilde{}"),
            '\n' => s.push_str("\\newline{}"),
            _ => s.push(c),
        }
    }
    s
}
pub fn hex([r, g, b]: Color) -> String {
    format!("{r:02X}{g:02X}{b:02X}")
}
pub fn path_ok(s: &str) -> bool {
    !s.is_empty() && !s.contains(['%', '#', '{', '}', '\\', '\n', '\r'])
}
#[derive(Default)]
struct Deps {
    names: BTreeSet<&'static str>,
    colors: BTreeSet<String>,
    warnings: BTreeSet<String>,
}
impl Deps {
    fn need(&mut self, n: &'static str) {
        self.names.insert(n);
    }
    fn color(&mut self, c: Color) -> String {
        self.need("xcolor");
        let h = hex(c);
        self.colors.insert(h.clone());
        format!("ttx{h}")
    }
    fn block(&mut self, b: &Block, w: f32, compact: bool) -> String {
        let mut v = match b.kind {
            1 => {
                self.need("graphicx");
                if !path_ok(&b.text) {
                    self.warnings
                        .insert("Select an image with a TeX-safe path".into());
                    return "\\fbox{Image}".into();
                }
                let mut opts = format!("width={:.2}mm", b.size[0].max(1.));
                if b.size[1] > 0. {
                    write!(opts, ",height={:.2}mm", b.size[1]).unwrap()
                }
                if b.lock {
                    opts.push_str(",keepaspectratio")
                }
                format!("\\includegraphics[{opts}]{{\\detokenize{{{}}}}}", b.text)
            }
            2 | 3 if !crate::inline::mixed_sentence(b) => {
                self.need("amsmath");
                let (expr, display) = crate::math::expression(b).unwrap();
                format!(
                    "\\({}{}\\)",
                    if display { "\\displaystyle " } else { "" },
                    expr
                )
            }
            4 | 5 => {
                self.need("enumitem");
                let env = if b.kind == 4 { "itemize" } else { "enumerate" };
                let mut s = String::new();
                let mut level = 0;
                for line in b.text.split('\n') {
                    let depth = (1 + (line.len() - line.trim_start_matches(' ').len()) / 2)
                        .min(3)
                        .min(level + 1);
                    while level > depth {
                        write!(s, "\\end{{{env}}}").unwrap();
                        level -= 1
                    }
                    while level < depth {
                        let label = if b.kind == 4 {
                            ""
                        } else {
                            [",label=\\arabic*.", ",label=\\alph*)", ",label=\\roman*."]
                                [b.numbering]
                        };
                        write!(s, "\\begin{{{env}}}[nosep,leftmargin=*{label}]").unwrap();
                        level += 1
                    }
                    write!(s, "\\item {} ", escape(line.trim_start())).unwrap()
                }
                s + &format!("\\end{{{env}}}").repeat(level)
            }
            6 => {
                if crate::math::expression(b).is_some() || crate::inline::mixed_sentence(b) {
                    self.need("amsmath");
                }
                b.text.clone()
            }
            _ => {
                let mut out = String::new();
                for part in crate::inline::parse(&b.text) {
                    match part {
                        crate::inline::Part::Text(text) => {
                            out += &escape(&text.replace(r"\$", "$"))
                        }
                        crate::inline::Part::Math { source, .. } => {
                            self.need("amsmath");
                            out += source;
                        }
                    }
                }
                out
            }
        };
        if v.is_empty() {
            v = "\\strut".into()
        }
        if b.bold {
            v = format!("{{\\bfseries {v}}}")
        }
        if b.italic {
            v = format!("{{\\itshape {v}}}")
        }
        if b.underline && b.kind == 0 {
            v = format!("\\underline{{{v}}}")
        }
        if b.color != [0; 3] {
            v = format!("{{\\color{{{}}}{v}}}", self.color(b.color))
        }
        if b.font != 10. {
            v = format!(
                "{{\\fontsize{{{}}}{{{:.2}}}\\selectfont {v}}}",
                b.font,
                b.font * 1.2
            )
        }
        if compact {
            return v;
        }
        if b.kind != 1 && (b.size[0] > 0. || b.size[1] > 0.) {
            let h = if b.size[1] > 0. {
                format!("[{}mm]", b.size[1])
            } else {
                String::new()
            };
            v = format!(
                "\\parbox[c]{h}{{{}mm}}{{{v}}}",
                if b.size[0] > 0. { b.size[0] } else { w }
            );
        }
        if b.size[0] + b.indent + b.offset[0].abs() > w + 0.01 {
            self.warnings
                .insert("A block is wider than its cell. Increase the column width.".into());
        }
        let mut before = b.indent + b.offset[0].max(0.);
        let mut after = (-b.offset[0]).max(0.);
        if b.align % 3 == 1 {
            before *= 2.;
            after *= 2.;
        }
        let align = ["\\raggedright", "\\centering", "\\raggedleft"][b.align % 3];
        let mut s = format!("{{{align} ");
        if before > 0. {
            write!(s, "\\hspace*{{{before:.2}mm}}").unwrap()
        }
        s += &v;
        if after > 0. {
            write!(s, "\\hspace*{{{after:.2}mm}}").unwrap()
        }
        s += "\\par}";
        let dy = b.offset[1] * if b.align / 3 == 1 { 2. } else { 1. };
        if dy > 0. {
            s = format!("\\vspace*{{{}mm}}{s}", dy);
        } else if dy < 0. {
            write!(s, "\\vspace*{{{}mm}}", -dy).unwrap()
        }
        s
    }
    fn cell(&mut self, t: &Table, id: u64, Area(r, c, x, y): Area) -> String {
        let cell = &t.cells[&id];
        let [top, bottom, left, right] = cell.pad;
        let w = (t.cols[c..=y].iter().sum::<f32>() - left - right).max(0.1);
        let h = (t.rows[r..=x]
            .iter()
            .map(|v| v.height + v.above + v.below)
            .sum::<f32>()
            - top
            - bottom
            - t.rows[r].above
            - t.rows[x].below)
            .max(0.1);
        let mut v = String::new();
        // Stretch glue allocates spare height between anchored blocks.
        let mut anchor = 0;
        for b in &cell.blocks {
            let next = (b.align / 3).max(anchor);
            if next > anchor {
                write!(v, "\\vskip 0pt plus {}fil ", next - anchor).unwrap()
            }
            anchor = next;
            v += &self.block(b, w, false);
        }
        if anchor < 2 {
            write!(v, "\\vskip 0pt plus {}fil ", 2 - anchor).unwrap()
        }
        let mut s = format!(
            "\\hspace*{{{left:.2}mm}}\\TabuTeXCell{{{w:.2}mm}}{{{h:.2}mm}}{{{:.2}mm}}{{{:.2}mm}}{{{v}}}\\hspace*{{{right:.2}mm}}",
            top + t.rows[r].above,
            bottom + t.rows[x].below
        );
        if !matches!(t.env, 6 | 7) {
            if x > r {
                self.need("multirow");
                s = format!("\\multirow{{{}}}{{*}}{{{s}}}", x - r + 1)
            }
            if cell.bg != WHITE {
                self.need("colortbl");
                s = format!("\\cellcolor{{{}}}{s}", self.color(cell.bg))
            }
        }
        s
    }
    fn rule(&mut self, t: &Table, r: usize) -> String {
        let mut s = String::new();
        let m = t.cols.len();
        let mut i = 0;
        while i < m {
            let l = t.h[r][i];
            let start = i;
            i += 1;
            while visible(t, Edge(true, r, start))
                && i < m
                && l == t.h[r][i]
                && visible(t, Edge(true, r, i))
            {
                i += 1
            }
            if !visible(t, Edge(true, r, start)) || l.kind == 0 {
                continue;
            }
            let full = start == 0 && i == m;
            if matches!(l.kind, 2..=5) || (!full && l.pt != 0.4) {
                self.need("booktabs");
                if full && (2..=4).contains(&l.kind) {
                    write!(s, "\\{}[{}pt]", RULES[l.kind], l.pt).unwrap()
                } else {
                    write!(
                        s,
                        "\\cmidrule[{}pt](l{{{}mm}}r{{{}mm}}){{{}-{i}}}",
                        l.pt,
                        l.trim[0],
                        l.trim[1],
                        start + 1
                    )
                    .unwrap()
                }
            } else if !full || l.kind == 9 {
                write!(s, "\\cline{{{}-{i}}}", start + 1).unwrap()
            } else if l.pt != 0.4 {
                self.need("booktabs");
                write!(s, "\\specialrule{{{}pt}}{{0pt}}{{0pt}}", l.pt).unwrap()
            } else {
                s += "\\hline"
            }
        }
        s
    }
    fn advanced(&mut self, t: &Table, spans: &BTreeMap<u64, Area>) -> String {
        self.need("tabularray");
        let mut opts = String::from("colspec={");
        for w in &t.cols {
            write!(opts, "Q[c,m,wd={w:.2}mm]").unwrap()
        }
        opts += "}, colsep=0pt, rowsep=0pt,\n";
        if t.env == 7 {
            writeln!(opts, "  rowhead={}, rowfoot={},", t.header, t.footer).unwrap()
        }
        for (&id, &Area(r, c, x, y)) in spans {
            let bg = t.cells[&id].bg;
            if x != r || c != y || bg != WHITE {
                let color = if bg == WHITE {
                    String::new()
                } else {
                    format!("bg={}", self.color(bg))
                };
                writeln!(
                    opts,
                    "  cell{{{}}}{{{}}}={{r={},c={}}}{{{color}}},",
                    r + 1,
                    c + 1,
                    x - r + 1,
                    y - c + 1
                )
                .unwrap()
            }
        }
        for (hor, lines) in [(true, &t.h), (false, &t.v)] {
            for (r, row) in lines.iter().enumerate() {
                for (c, &l) in row.iter().enumerate() {
                    if l.kind == 0 || !visible(t, Edge(hor, r, c)) {
                        continue;
                    }
                    let (name, i, j) = if hor {
                        ("hline", r + 1, c + 1)
                    } else {
                        ("vline", c + 1, r + 1)
                    };
                    let style = match l.kind {
                        6 => "dashed",
                        7 => "dotted",
                        _ => "solid",
                    };
                    let color = self.color(l.color);
                    for k in 1..=if l.kind == 8 { 2 } else { 1 } {
                        writeln!(
                            opts,
                            "  {name}{{{i}}}={{{k}}}{{{j}}}{{{style},fg={color},wd={}pt}},",
                            l.pt
                        )
                        .unwrap()
                    }
                }
            }
        }
        opts
    }
}
pub fn visible(t: &Table, Edge(h, r, c): Edge) -> bool {
    if h {
        r == 0 || r == t.rows.len() || t.grid[r - 1][c] != t.grid[r][c]
    } else {
        c == 0 || c == t.cols.len() || t.grid[r][c - 1] != t.grid[r][c]
    }
}
pub fn generate(t: &Table, indent: usize, base: &Path) -> Source {
    let mut src = Source {
        page_width: (t.base_width() + 32.).max(210.),
        ..Default::default()
    };
    let mut d = Deps::default();
    let adv = matches!(t.env, 6 | 7);
    let multi = matches!(t.env, 4 | 7);
    let float = t.float_placement().is_some();
    let wrapper = if t.env == 5 { "table*" } else { "table" };
    let env = [
        "tabular",
        "tabular",
        "tabular*",
        "tabularx",
        "longtable",
        "tabular",
        "tblr",
        "longtblr",
        "tabularx",
    ][t.env];
    let spans = t.spans();
    let n = t.rows.len();
    let m = t.cols.len();
    for cell in t.cells.values() {
        for b in &cell.blocks {
            if b.kind == 1 && b.text.to_lowercase().ends_with(".svg") {
                d.warnings
                    .insert("Use PNG, JPEG or PDF for directly copyable LaTeX images".into());
            }
            if b.kind == 1 && !base.join(&b.text).is_file() {
                d.warnings.insert(format!("Missing image: {}", b.text));
            }
        }
    }
    if !adv
        && (t.h.iter().chain(&t.v).flatten().any(|l| l.advanced())
            || t.v.iter().flatten().any(|l| l.kind != 0 && l.pt != 0.4))
    {
        // Preview the styled table without changing the selected environment.
        let mut preview = t.clone();
        preview.env = if multi { 7 } else { 6 };
        let mut output = generate(&preview, indent, base);
        output.convert = true;
        output.warnings.insert(
            0,
            "Previewing tabularray for styled borders. Convert before typeset export.".into(),
        );
        return output;
    }
    if adv && t.h.iter().flatten().any(|l| l.trim != [0.; 2]) {
        d.warnings
            .insert("Rule trimming requires classic booktabs".into());
    }
    if multi
        && spans.values().any(|a| {
            (a.0 < t.header && a.2 >= t.header) || (a.0 < n - t.footer && a.2 >= n - t.footer)
        })
    {
        d.warnings
            .insert("A merged cell crosses a repeating header or footer".into());
    }
    // Keep ordinary grids readable without sacrificing column dimensions.
    let compact = !adv
        && t.rows.iter().all(|r| r == &Row::default())
        && spans.iter().all(|(&id, &Area(r, c, x, y))| {
            let cell = &t.cells[&id];
            let b = &cell.blocks[0];
            r == x
                && c == y
                && cell.pad == [1.5, 1.5, 2., 2.]
                && cell.blocks.len() == 1
                && cell.bg == WHITE
                && (b.kind == 0 || b.kind == 2)
                && b.size == [0.; 2]
                && b.offset == [0.; 2]
                && b.indent == 0.
                && b.align / 3 == 1
                && t.cols[c] > 4.
                && b.align == t.cells[&t.grid[0][c]].blocks[0].align
                && t.v[r] == t.v[0]
        });
    let s = &mut src.code;
    let label = if t.label.is_empty() {
        String::new()
    } else {
        format!("\\label{{{}}}", t.label)
    };
    let cap = escape(&t.caption);
    if !label.is_empty() && cap.is_empty() {
        d.warnings
            .insert("Add a caption to activate the label".into());
    }
    if let Some(placement) = t.float_placement() {
        if placement == "H" {
            d.names.insert("float");
        }
        writeln!(s, "\\begin{{{wrapper}}}[{placement}]").unwrap();
    } else {
        s.push_str("\\begingroup\n")
    }
    let pad = " ".repeat(indent);
    if !multi {
        writeln!(
            s,
            "{pad}{}",
            ["\\raggedright", "\\centering", "\\raggedleft"][t.align]
        )
        .unwrap();
        if !cap.is_empty() {
            writeln!(s, "{pad}\\caption{{{cap}}}{label}").unwrap()
        }
    }
    if compact {
        d.need("array");
        writeln!(
            s,
            "{pad}\\setlength{{\\tabcolsep}}{{2mm}}\n{pad}\\renewcommand{{\\arraystretch}}{{2.13}}"
        )
        .unwrap();
    } else {
        // Natural content height is a lower bound, including large pictures and lists.
        s.push_str(
            r"  \long\def\TabuTeXCell#1#2#3#4#5{%
    \parbox[c]{#1}{\vspace*{#3}%
      \setbox0=\vbox{\hsize=#1\relax #5}%
      \ifdim\dimexpr\ht0+\dp0\relax<#2\relax
        \vbox to #2{\unvbox0}%
      \else\box0\fi
      \vspace*{#4}}}
",
        );
    }
    if !adv && !compact {
        writeln!(s, "{pad}\\setlength{{\\tabcolsep}}{{0pt}}").unwrap()
    }
    if matches!(env, "tabularx" | "longtable") {
        d.need(env)
    }
    let mut spec = String::new();
    let vert = |r: usize, c: usize| if t.v[r][c].kind != 0 { "|" } else { "" };
    for c in 0..m {
        spec += vert(0, c);
        let alignment = ["\\raggedright", "\\centering", "\\raggedleft"]
            [t.cells[&t.grid[0][c]].blocks[0].align % 3];
        if compact && env != "tabularx" {
            write!(
                spec,
                ">{{{alignment}\\arraybackslash}}m{{{:.2}mm}}",
                t.cols[c] - 4.
            )
            .unwrap()
        } else if env == "tabularx" {
            d.need("array");
            write!(
                spec,
                ">{{\\hsize={:.5}\\hsize\\linewidth=\\hsize{alignment}\\arraybackslash}}X",
                t.cols[c] * m as f32 / t.base_width()
            )
            .unwrap()
        } else {
            spec.push('c')
        }
    }
    spec += vert(0, m);
    let pos = ["l", "c", "r"][t.align];
    let args = match t.env {
        2 => format!("{{{:.2}mm}}{{@{{\\extracolsep{{\\fill}}}}{spec}}}", t.width),
        3 | 8 => format!("{{{:.2}mm}}{{{spec}}}", t.width),
        4 => format!("[{pos}]{{{spec}}}"),
        6 | 7 => {
            let options = if t.env == 7 {
                let mut v = format!("halign={pos}");
                if !cap.is_empty() {
                    write!(v, ",caption={{{cap}}}").unwrap();
                    if !t.label.is_empty() {
                        write!(v, ",label={{{}}}", t.label).unwrap()
                    }
                } else {
                    v += ",entry=none,label=none"
                }
                format!("[{v}]")
            } else {
                String::new()
            };
            format!("{options}{{\n{}{pad}}}", d.advanced(t, &spans))
        }
        _ => format!("{{{spec}}}"),
    };
    writeln!(s, "{pad}\\begin{{{env}}}{args}").unwrap();
    if t.env == 4 && !cap.is_empty() {
        writeln!(s, "{pad}{pad}\\caption{{{cap}}}{label}\\\\").unwrap()
    }
    let mut order: Vec<_> = (0..n).collect();
    if t.env == 4 && t.footer > 0 {
        let h = t.header;
        order = (0..h)
            .chain(n - t.footer..n)
            .chain(h..n - t.footer)
            .collect();
    }
    for r in order {
        if !adv {
            let rule = d.rule(t, r);
            if !rule.is_empty() {
                writeln!(s, "{pad}{pad}{rule}").unwrap()
            }
        }
        s.push_str(&pad.repeat(2));
        let mut c = 0;
        while c < m {
            if c > 0 {
                s.push_str(" & ")
            }
            let id = t.grid[r][c];
            let a = spans[&id];
            let start = s.len();
            let mut text = if compact {
                d.block(&t.cells[&id].blocks[0], t.cols[c] - 4., true)
            } else if r == a.0 && c == a.1 {
                d.cell(t, id, a)
            } else {
                String::new()
            };
            if !adv && (a.3 > c || vert(r, c) != vert(0, c) || vert(r, a.3 + 1) != vert(0, a.3 + 1))
            {
                text = format!(
                    "\\multicolumn{{{}}}{{{}c{}}}{{{text}}}",
                    a.3 - c + 1,
                    if c == 0 { vert(r, c) } else { "" },
                    vert(r, a.3 + 1)
                )
            }
            s.push_str(&text);
            if r == a.0 && c == a.1 {
                src.marks.insert(id, start..s.len());
            }
            c = if adv { c + 1 } else { a.3 + 1 };
        }
        s.push_str(" \\\\\n");
        if t.env == 4 && r + 1 == t.header {
            writeln!(s, "{pad}{pad}\\endhead").unwrap()
        }
        if t.env == 4 && t.footer > 0 && r + 1 == n {
            writeln!(s, "{pad}{pad}{}\\endfoot", d.rule(t, n)).unwrap()
        }
    }
    if !adv && (t.env != 4 || t.footer == 0) {
        let rule = d.rule(t, n);
        if !rule.is_empty() {
            writeln!(s, "{pad}{pad}{rule}").unwrap()
        }
    }
    writeln!(s, "{pad}\\end{{{env}}}").unwrap();
    if float {
        writeln!(s, "\\end{{{wrapper}}}").unwrap()
    } else {
        s.push_str("\\par\n\\endgroup\n")
    }
    for name in [
        "float",
        "xcolor",
        "array",
        "colortbl",
        "booktabs",
        "multirow",
        "graphicx",
        "amsmath",
        "enumitem",
        "tabularx",
        "longtable",
        "tabularray",
    ] {
        if d.names.contains(name) {
            writeln!(src.packages, "\\usepackage{{{name}}}").unwrap()
        }
    }
    for h in d.colors {
        writeln!(src.packages, "\\definecolor{{ttx{h}}}{{HTML}}{{{h}}}").unwrap()
    }
    src.warnings = d.warnings.into_iter().collect();
    src
}
