# TabuTeX

TabuTeX is a Rust desktop editor for designing LaTeX tables on Linux. Edit the grid on the left and copy the generated LaTeX on the right. Start with **Create a table** or choose **Open project**. Opening a .tabutex file directly skips this screen.

![TabuTeX previewing a formula as the cell is edited](assets/editor.png)

## Install on Arch Linux

The package installs the **TabuTeX** application menu entry, icon, project file association and example tables. Run these commands as your regular user. If Rust and Cargo are already installed, omit `rustup` and the `rustup default stable` step.

```sh
sudo pacman -S --needed base-devel git rustup
rustup default stable
git clone https://github.com/matteofrongillo/TabuTeX.git
cd TabuTeX/packaging/arch
export CARGO_TARGET_DIR="$HOME/rust_target"
BUILDDIR="$(mktemp -d)" makepkg -si
```

Search for **TabuTeX** in the application menu or run `tabutex`. The PKGBUILD uses the surrounding checkout. Keep it together and use a native Linux filesystem for the build directory. File dialogs need a desktop portal backend such as `xdg-desktop-portal-kde` on Plasma.

The live preview works offline without a TeX installation. For PDF, SVG and PNG export, install the optional tools.

```sh
sudo pacman -S --needed tectonic poppler
```

### Run from source on Linux

Use current stable Rust, a C linker, OpenGL, libxkbcommon and a Wayland or X11 desktop. From the repository root, try the mixed text and math example.

```sh
export CARGO_TARGET_DIR="$HOME/rust_target"
cargo run --release --locked -- examples/inline-math.tabutex
```

## Editing the grid

Double-click a cell or press **F2**. The input above the grid shows the source while the cell previews the result. Try `The temperature is $T = 25,^{\circ}\mathrm{C}$`. Use **Tab** to move right and **Shift+Tab** to move left. Navigation wraps between rows and skips covered cells in merged regions.

Right-click a row number or column letter for operations on that selection. Hold **Ctrl** and turn the mouse wheel over the grid to zoom.

![Column actions in TabuTeX](assets/columns.png)

## Design a table

1. Choose **+ New**. Select the environment, design, dimensions, width and alignment. The Table tab controls caption, label, float placement and repeating header or footer rows.
2. Right-click a cell for editing, insertion, clipboard and split or merge actions. Right-click within a selected range to keep it selected. Use Shift+Enter for another line. The Properties panel edits the selected block. Click a column letter or row number to select a column or row. Drag across headers or Shift-click to extend the selection. Right-click a selected header to resize, duplicate, move or remove the selection, or add the same number of rows above or below or columns to the left or right. Use Ctrl+scroll over the canvas to zoom from 30% to 300%. Drag or Shift-click across cells for a range.
3. Use **Home** for font controls and nine alignment anchors. The inspector sets width, height, indentation, offsets, fill and padding in millimetres. A zero text dimension uses the natural size. Select **Layout** to set track dimensions, spacing, distribution and order.
4. Click a border to open **Borders**, or right-click it for a local menu. Choose a rule, colour and thickness. Select **Full line** before applying a change to a complete boundary. Draw, erase and pick styles directly on the grid. The **Apply to** menu applies the brush to selected cells. Drag a boundary to resize. Dotted grey guides represent absent borders.
5. Use **Merge** on a range or **Split** on a cell. Splitting creates a finer underlying grid and spans the neighbours. Merging keeps nonempty content as blocks in the first cell. Unmerge creates blank neighbours. Undo restores the exact previous arrangement. Reordering that would break an existing rectangular span is rejected.
6. The **Insert** tab adds text, PNG or JPEG images, PDF graphics, equations, lists and raw LaTeX. Use the block selector to switch between objects. Drag the round handle to reposition a block inside its cell and the square to resize it. For a vertically centred picture aligned to the right, select the picture and choose **Middle right**.
7. In a **Text** block, mix prose with inline math using paired `$...$` or `\(...\)`. For example, type `The temperature is $T = 25,^{\circ}\mathrm{C}$`. Use `\$` for a literal dollar sign. The Properties editor shows the input while the canvas renders it. Several expressions can share one line. Open [the mixed text example](examples/inline-math.tabutex) to try it.
8. In **Inline math** or **Display math**, enter an expression such as `a\cdot b` or `\frac{1}{2}mv^2`. Wrappers such as `$...$`, `\(...\)`, `\[...\]`, `math`, `displaymath` and `equation` are recognized and normalized to a single math block. For an exact numbered environment, use **Raw LaTeX**. See [the example project](examples/equations.tabutex). For lists, use one item per line and two spaces per nested level, up to three levels. Text outside inline expressions is escaped. Raw blocks are inserted verbatim. Supply any additional packages required by custom commands yourself.
9. Choose a light, dark or system theme in Settings. The paper stays white by default. Adaptive paper and border guides only affect the editor. The GitHub icon in Settings opens [Matteo Frongillo's profile](https://github.com/matteofrongillo).

## LaTeX and output

The read-only pane highlights the selected cell. Copy the required packages into your preamble and the table into the document body, or copy the full standalone document. Save a fragment or a standalone file from **File → Export**. Standard tables use `tabular`, `tabular*`, `tabularx` or `longtable`. The `table` and `table*` presets wrap a `tabular` in a float. A caption on a standalone short table adds a float. Multipage tables stay outside floats.

Use **Convert to tabularray** for coloured, dashed, dotted or double borders and variable vertical rule widths. The live code previews the advanced environment immediately. Confirm the switch before typeset export. Use classic booktabs for trimmed horizontal rules. Resolve warnings before typeset export. A helper macro local to the table handles rich cell layout. The canvas approximates TeX line breaks, alignment, spans and font metrics. Math blocks and standalone wrapped formulas in raw LaTeX use a local Rust renderer. Properties shows editable source while the canvas previews the expression. The preview omits equation numbers and falls back to source for incomplete or unsupported syntax. Other raw commands and PDF images show their source or filename.

PDF, SVG and PNG export runs Tectonic with `--untrusted` on an isolated temporary copy, then uses Poppler's `pdftocairo` and Rust PDF processing to trim margins and convert pages. Only export trusted projects. Review paths and raw code first. The first export may need internet access to fetch packages. PNG resolution is configurable in Settings. Multipage SVG and PNG output uses numbered files. PDF keeps the pages together. Tectonic is never run by Cargo tests.

## Files and recovery

Projects are versioned JSON files with the extension `.tabutex`. Images are linked relative to the project when possible. Use **File → Collect project and assets** to create a portable copy with an adjacent assets directory. Saving a TeX file rebases image references to the output folder. For clipboard copies keep paths valid relative to the main document. Recovery and preferences use the user configuration directory. Recovery snapshots are written every 15 seconds while there are unsaved changes. Keep one editing session open at a time because the recovery file is shared.

## Shortcuts and checks

| Shortcut | Action |
|---|---|
| Ctrl+N / O / S | New, open, save |
| Ctrl+Z / Y | Undo, redo |
| Ctrl+A | Select table |
| Ctrl+C / X / V | Copy, cut, paste cells or text |
| Ctrl+F | Search and replace |
| Tab / Shift+Tab | Next / previous cell |
| Ctrl+scroll | Zoom the canvas |
| Arrows, F2, Delete | Navigate, edit, clear content |

```sh
export CARGO_TARGET_DIR="$HOME/rust_target"
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Tests cover the grid, source generation, project round trips, user interactions and export commands. With Poppler installed, a two-page synthetic PDF exercises actual cropping and conversion. End-to-end Tectonic output still requires manual verification.

## Licence

TabuTeX is distributed under the [MIT licence](LICENSE). The [GitHub icon](https://github.com/FortAwesome/Font-Awesome/blob/6.x/svgs/brands/github.svg) is from Font Awesome Free 6.7.2, copyright 2024 Fonticons, Inc., under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Its fill was adapted for theme tinting. GitHub is a trademark of its respective owner.

The interface uses Noto Sans Regular, copyright 2022 The Noto Project Authors, distributed under the [SIL Open Font License 1.1](assets/NotoSans-OFL.txt). The font is embedded in the application. It does not change the document typeface or the LaTeX source font.

Table text uses Computer Modern Unicode by Andrey Panov, distributed under the [SIL Open Font License](assets/cmu/OFL.txt).

Formula previews use [LaTeX-Rust](https://github.com/jscarr64/LaTeX-Rust) with STIX Two Math. See the [renderer licence](assets/math/LICENSE-MIT), [font licence](assets/math/OFL.txt) and [third-party notices](assets/math/NOTICE).
