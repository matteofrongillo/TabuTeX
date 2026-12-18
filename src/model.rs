use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const ENVS: [&str; 9] = [
    "table + tabular",
    "tabular",
    "tabular*",
    "tabularx",
    "longtable",
    "table* + tabular",
    "tblr",
    "longtblr",
    "table + tabularx",
];
pub const STYLES: [&str; 6] = [
    "Plain",
    "Full grid",
    "Academic",
    "Striped",
    "Colour header",
    "Borderless",
];
pub const RULES: [&str; 10] = [
    "None",
    "Solid / hline",
    "toprule",
    "midrule",
    "bottomrule",
    "cmidrule",
    "Dashed",
    "Dotted",
    "Double",
    "cline",
];
pub const KINDS: [&str; 7] = [
    "Text",
    "Image",
    "Inline math",
    "Display math",
    "Bullets",
    "Numbered",
    "Raw LaTeX",
];
pub type Color = [u8; 3];
pub const WHITE: Color = [255; 3];
pub type Pos = (usize, usize);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area(pub usize, pub usize, pub usize, pub usize);
impl Area {
    pub fn single((r, c): Pos) -> Self {
        Self(r, c, r, c)
    }
    pub fn contains(self, (r, c): Pos) -> bool {
        (self.0..=self.2).contains(&r) && (self.1..=self.3).contains(&c)
    }
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub struct Line {
    pub kind: usize,
    pub color: Color,
    pub pt: f32,
    pub trim: [f32; 2],
}
impl Line {
    pub fn new(kind: usize) -> Self {
        Self {
            kind,
            color: [0; 3],
            pt: if matches!(kind, 2 | 4) { 0.8 } else { 0.4 },
            trim: [0.; 2],
        }
    }
    pub fn advanced(self) -> bool {
        self.kind != 0 && (matches!(self.kind, 6..=8) || self.color != [0; 3])
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Block {
    pub kind: usize,
    pub text: String,
    pub font: f32,
    pub color: Color,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub align: usize,
    pub offset: [f32; 2],
    pub indent: f32,
    pub size: [f32; 2],
    pub lock: bool,
    pub numbering: usize,
}
impl Block {
    pub fn new(kind: usize) -> Self {
        Self {
            kind,
            text: String::new(),
            font: 10.,
            color: [0; 3],
            bold: false,
            italic: false,
            underline: false,
            align: 3,
            offset: [0.; 2],
            indent: 0.,
            size: if kind == 1 { [20., 0.] } else { [0.; 2] },
            lock: true,
            numbering: 0,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Cell {
    pub blocks: Vec<Block>,
    pub bg: Color,
    pub pad: [f32; 4],
}
impl Default for Cell {
    fn default() -> Self {
        Self {
            blocks: vec![Block::new(0)],
            bg: WHITE,
            pad: [1.5, 1.5, 2., 2.],
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Row {
    pub height: f32,
    pub above: f32,
    pub below: f32,
}
impl Default for Row {
    fn default() -> Self {
        Self {
            height: 9.,
            above: 0.,
            below: 0.,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Table {
    pub version: u8,
    pub env: usize,
    pub caption: String,
    pub label: String,
    pub placement: String,
    // Explicit placement can wrap a captionless tabular without changing its environment.
    #[serde(default)]
    pub wrap_table: bool,
    pub align: usize,
    pub width: f32,
    pub header: usize,
    pub footer: usize,
    pub rows: Vec<Row>,
    pub cols: Vec<f32>,
    pub grid: Vec<Vec<u64>>,
    pub cells: BTreeMap<u64, Cell>,
    pub h: Vec<Vec<Line>>,
    pub v: Vec<Vec<Line>>,
    next: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge(pub bool, pub usize, pub usize); // horizontal, row, column
impl Table {
    pub fn optional_float(&self) -> bool {
        matches!(self.env, 1..=3 | 6) && self.caption.is_empty()
    }

    pub fn float_placement(&self) -> Option<&str> {
        if matches!(self.env, 4 | 7) || (self.optional_float() && !self.wrap_table) {
            None
        } else if self.placement.is_empty() {
            Some("H")
        } else {
            Some(&self.placement)
        }
    }

    pub fn set_placement(&mut self, value: &str) {
        self.wrap_table = self.optional_float() && !value.is_empty();
        self.placement = if value.is_empty() { "H" } else { value }.into();
    }

    pub fn placement_options(&self) -> Vec<&str> {
        // All nonempty subsets of h, t, b and p, with and without relaxed limits.
        let mut options = vec![
            "H", "h", "t", "b", "p", "ht", "hb", "hp", "tb", "tp", "bp", "htb", "htp", "hbp",
            "tbp", "htbp", "!h", "!t", "!b", "!p", "!ht", "!hb", "!hp", "!tb", "!tp", "!bp",
            "!htb", "!htp", "!hbp", "!tbp", "!htbp",
        ];
        if self.optional_float() {
            options.insert(0, "");
        }
        if !self.placement.is_empty() && !options.contains(&self.placement.as_str()) {
            options.push(&self.placement);
        }
        options
    }

    pub fn new(n: usize, m: usize, env: usize, style: usize) -> Self {
        let mut t = Self {
            version: 1,
            env,
            caption: String::new(),
            label: String::new(),
            placement: "H".into(),
            wrap_table: false,
            align: 1,
            width: 150.,
            header: 0,
            footer: 0,
            rows: vec![Row::default(); n],
            cols: vec![150. / m as f32; m],
            grid: vec![vec![0; m]; n],
            cells: BTreeMap::new(),
            h: vec![vec![Line::new(0); m]; n + 1],
            v: vec![vec![Line::new(0); m + 1]; n],
            next: 1,
        };
        for r in 0..n {
            for c in 0..m {
                t.grid[r][c] = t.add(Cell::default());
            }
        }
        t.style(style);
        t
    }
    pub fn style(&mut self, k: usize) {
        let n = self.rows.len();
        for (r, row) in self.h.iter_mut().enumerate() {
            row.fill(Line::new(match k {
                1 => 1,
                2 if r == 0 => 2,
                2 if r == n => 4,
                2 if r == 1 => 3,
                0 if r == 0 || r == 1 || r == n => 1,
                _ => 0,
            }))
        }
        for row in &mut self.v {
            row.fill(Line::new(usize::from(k == 1)))
        }
        for (id, Area(r, ..)) in self.spans() {
            let cell = self.cells.get_mut(&id).unwrap();
            cell.bg = match k {
                3 if r % 2 == 1 => [232, 241, 247],
                4 if r == 0 => [24, 84, 99],
                _ => WHITE,
            };
            for b in &mut cell.blocks {
                b.bold = r == 0 && k != 5;
                b.color = if k == 4 && r == 0 { WHITE } else { [0; 3] };
            }
        }
    }
    fn add(&mut self, cell: Cell) -> u64 {
        let id = self.next;
        self.next += 1;
        self.cells.insert(id, cell);
        id
    }
    pub fn id(&self, p: Pos) -> u64 {
        self.grid[p.0][p.1]
    }
    pub fn spans(&self) -> BTreeMap<u64, Area> {
        let mut out = BTreeMap::new();
        for (r, row) in self.grid.iter().enumerate() {
            for (c, &id) in row.iter().enumerate() {
                let a = out.entry(id).or_insert(Area::single((r, c)));
                a.2 = r;
                a.3 = a.3.max(c);
                a.1 = a.1.min(c);
            }
        }
        out
    }
    pub fn area(&self, a: Pos, b: Pos) -> Area {
        let spans = self.spans();
        let mut q = Area(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
        loop {
            let old = q;
            for r in old.0..=old.2 {
                for c in old.1..=old.3 {
                    let s = spans[&self.grid[r][c]];
                    q = Area(q.0.min(s.0), q.1.min(s.1), q.2.max(s.2), q.3.max(s.3));
                }
            }
            if old == q {
                return q;
            }
        }
    }
    pub fn validate(&self) -> Result<()> {
        let (n, m) = (self.rows.len(), self.cols.len());
        ensure!(
            self.version == 1
                && self.env < ENVS.len()
                && self
                    .label
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ":_-.".contains(ch))
                && (self.placement == "H" || self.placement.chars().all(|ch| "htbp!".contains(ch)))
                && self.align < 3
                && n > 0
                && m > 0
                && n <= 500
                && m <= 100
                && self.header <= n
                && self.footer <= n - self.header,
            "Invalid table or version"
        );
        ensure!(
            self.grid.len() == n
                && self.grid.iter().all(|x| x.len() == m)
                && self.h.len() == n + 1
                && self.v.len() == n
                && self.h.iter().all(|x| x.len() == m)
                && self.v.iter().all(|x| x.len() == m + 1),
            "Invalid grid"
        );
        ensure!(
            self.width > 0.
                && self.width <= 10000.
                && self.cols.iter().all(|&x| x > 0. && x <= 10000.)
                && self.rows.iter().all(|x| x.height > 0.
                    && [x.height, x.above, x.below]
                        .iter()
                        .all(|n| (0.0..=10000.).contains(n)))
                && self
                    .h
                    .iter()
                    .chain(&self.v)
                    .flatten()
                    .all(|l| l.kind < RULES.len()
                        && l.pt > 0.
                        && l.pt <= 10.
                        && l.trim.iter().all(|v| (0.0..=1000.).contains(v))),
            "Invalid dimensions or rule"
        );
        let spans = self.spans();
        ensure!(
            spans.len() == self.cells.len() && self.next < u64::MAX - 100000,
            "Invalid identifiers"
        );
        for (id, Area(r, c, x, y)) in spans {
            ensure!(
                id < self.next
                    && self.cells.contains_key(&id)
                    && (r..=x).all(|i| self.grid[i][c..=y].iter().all(|&k| k == id)),
                "Operation would break a span"
            );
            let b = &self.cells[&id].blocks;
            ensure!(
                self.cells[&id]
                    .pad
                    .iter()
                    .all(|v| (0.0..=1000.).contains(v))
                    && !b.is_empty()
                    && b.iter().all(|v| v.kind < 7
                        && v.align < 9
                        && v.numbering < 3
                        && v.font > 0.
                        && v.font <= 96.
                        && v.offset.iter().all(|x| x.abs() <= 10000.)
                        && v.size.iter().all(|x| (0.0..=10000.).contains(x))
                        && (0.0..=1000.).contains(&v.indent)),
                "Invalid block"
            );
        }
        Ok(())
    }
    pub fn line(&self, Edge(h, r, c): Edge) -> Line {
        if h { self.h[r][c] } else { self.v[r][c] }
    }
    pub fn set(&mut self, Edge(h, r, c): Edge, l: Line) {
        if h {
            self.h[r][c] = l
        } else {
            self.v[r][c] = l
        }
    }
    pub fn merge(&mut self, Area(r, c, x, y): Area) {
        let first = self.grid[r][c];
        for i in r..=x {
            for j in c..=y {
                let id = self.grid[i][j];
                if id != first
                    && let Some(cell) = self.cells.remove(&id)
                {
                    let blocks = &mut self.cells.get_mut(&first).unwrap().blocks;
                    blocks.extend(cell.blocks.into_iter().filter(|b| !b.text.is_empty()));
                }
                self.grid[i][j] = first;
            }
        }
    }
    pub fn unmerge(&mut self, p: Pos) {
        let id = self.id(p);
        let Area(r, c, x, y) = self.spans()[&id];
        for i in r..=x {
            for j in c..=y {
                if (i, j) != (r, c) {
                    let mut cell = self.cells[&id].clone();
                    cell.blocks = vec![Block::new(0)];
                    self.grid[i][j] = self.add(cell);
                }
            }
        }
    }
    fn transpose(&mut self) {
        fn flip<T: Copy>(a: &[Vec<T>]) -> Vec<Vec<T>> {
            (0..a[0].len())
                .map(|c| a.iter().map(|r| r[c]).collect())
                .collect()
        }
        self.grid = flip(&self.grid);
        (self.h, self.v) = (flip(&self.v), flip(&self.h));
    }
    // Operate on either axis by transposing only topology and borders.
    pub fn axis(&mut self, col: bool, i: usize, action: usize) -> Result<()> {
        self.axis_range(col, i, i, action)
    }

    // Work on a copy so a move that separates parts of a span leaves the table intact.
    pub fn axis_range(
        &mut self,
        col: bool,
        first: usize,
        last: usize,
        action: usize,
    ) -> Result<()> {
        let n = if col {
            self.cols.len()
        } else {
            self.rows.len()
        };
        ensure!(
            first <= last && last <= n && (last < n || action == 0),
            "Invalid row or column"
        );
        let count = last - first + 1;
        let mut t = self.clone();
        if col {
            t.transpose()
        }
        match action {
            0 | 1 | 5 => {
                ensure!(
                    n + count <= if col { 100 } else { 500 },
                    "Grid limit is 500 rows × 100 columns"
                );
                let at = if action == 0 { first } else { last + 1 };
                let mut ids = HashMap::new();
                // Duplicate each merged cell only once, even across several selected tracks.
                for offset in 0..count {
                    let source = (first + offset).min(n - 1);
                    let mut row = if col {
                        self.grid.iter().map(|r| r[source]).collect::<Vec<_>>()
                    } else {
                        self.grid[source].clone()
                    };
                    for (j, id) in row.iter_mut().enumerate() {
                        if at > 0 && at < n && t.grid[at - 1][j] == t.grid[at + offset][j] {
                            *id = t.grid[at - 1][j]
                        } else if action == 1 {
                            *id = *ids
                                .entry(*id)
                                .or_insert_with(|| t.add(self.cells[id].clone()));
                        } else {
                            *id = t.add(Cell::default());
                        }
                    }
                    let insert = at + offset;
                    let src = if source >= at {
                        source + offset
                    } else {
                        source
                    };
                    let boundary = if action == 1 {
                        t.h[source].clone()
                    } else {
                        vec![Line::new(1); row.len()]
                    };
                    t.grid.insert(insert, row);
                    t.v.insert(insert, t.v[src].clone());
                    t.h.insert(if at == 0 { insert + 1 } else { insert }, boundary);
                    if col {
                        t.cols.insert(insert, self.cols[source])
                    } else {
                        t.rows.insert(insert, self.rows[source].clone())
                    }
                }
            }
            2 => {
                ensure!(count < n, "Keep at least one row and one column");
                t.grid.drain(first..=last);
                t.v.drain(first..=last);
                let boundary = first.max(1);
                t.h.drain(boundary..boundary + count);
                if col {
                    t.cols.drain(first..=last);
                } else {
                    t.rows.drain(first..=last);
                    t.header = t.header.min(n - count);
                    t.footer = t.footer.min(n - count - t.header);
                }
                let keep = t.spans();
                t.cells.retain(|id, _| keep.contains_key(id));
            }
            3 | 4 => {
                let (start, end, rotation) = if action == 3 {
                    ensure!(first > 0, "Already at the start");
                    (first - 1, last, 1)
                } else {
                    ensure!(last + 1 < n, "Already at the end");
                    (first, last + 1, count)
                };
                t.grid[start..=end].rotate_left(rotation);
                t.v[start..=end].rotate_left(rotation);
                if col {
                    t.cols[start..=end].rotate_left(rotation)
                } else {
                    t.rows[start..=end].rotate_left(rotation)
                }
            }
            _ => anyhow::bail!("Unknown operation"),
        }
        if col {
            t.transpose()
        }
        t.validate()?;
        *self = t;
        Ok(())
    }
    pub fn split(&mut self, p: Pos, n: usize, m: usize) -> Result<()> {
        let id = self.id(p);
        let Area(r, c, x, y) = self.spans()[&id];
        let (a, b) = (x + 1 - r, y + 1 - c);
        ensure!(
            n > 0
                && m > 0
                && self.rows.len() + n.saturating_sub(a) <= 500
                && self.cols.len() + m.saturating_sub(b) <= 100,
            "Grid limit is 500 × 100"
        );
        for (col, start, len, count) in [(false, r, a, n), (true, c, b, m)] {
            if count <= len {
                continue;
            }
            if col {
                self.transpose()
            }
            let at = start + len - 1;
            let factor = count - len + 1;
            if col {
                self.cols[at] /= factor as f32
            } else {
                self.rows[at].height /= factor as f32
            }
            for _ in 1..factor {
                self.grid.insert(at, self.grid[at].clone());
                self.v.insert(at, self.v[at].clone());
                self.h
                    .insert(at + 1, vec![Line::new(1); self.grid[0].len()]);
                if col {
                    self.cols.insert(at, self.cols[at]);
                } else {
                    self.rows.insert(at, self.rows[at].clone());
                }
            }
            if col {
                self.transpose()
            }
        }
        for i in 0..n {
            for j in 0..m {
                if (i, j) == (0, 0) {
                    continue;
                }
                let mut cell = self.cells[&id].clone();
                cell.blocks = vec![Block::new(0)];
                let new = self.add(cell);
                for u in r + i * a.max(n) / n..r + (i + 1) * a.max(n) / n {
                    self.grid[u][c + j * b.max(m) / m..c + (j + 1) * b.max(m) / m].fill(new);
                }
            }
        }
        self.validate()
    }
    pub fn base_width(&self) -> f32 {
        self.cols.iter().sum()
    }
    pub fn resize(&mut self, w: f32) {
        let k = w / self.base_width();
        for x in &mut self.cols {
            *x *= k
        }
        self.width = w
    }
}
