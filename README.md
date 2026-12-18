# TabuTeX

Build LaTeX tables visually. Edit cells, merge headers and draw borders while TabuTeX updates the LaTeX beside your table. Select a cell to find its source in the code panel.

**[Open TabuTeX in your browser](https://lunarnotes.ch/tabutex)** · [Install on Linux](#install-on-linux) · [Example projects](#example-projects)

**Windows desktop is coming soon.** You can already use TabuTeX on Windows through the website without installing anything.

![TabuTeX on Linux showing inline equations in a table of physical quantities, with the generated LaTeX and required packages alongside](assets/editor.png)

## Working with the grid

Right-click a column letter or row number to insert, duplicate, move, resize or delete it. Drag across several headers first to apply the same action to all of them.

![TabuTeX in the browser with column B selected and its right-click menu open on the coloured example](assets/columns.png)

| To do this | Use |
| --- | --- |
| Pan a large table | Hold the middle mouse button and drag |
| Zoom from 30% to 300% | Ctrl + mouse wheel over the grid |
| Give the grid or code more room | Drag the dividers beside **LaTeX**, above **Properties** or above **Required packages** |
| Move between cells | Arrow keys, Tab or Shift+Tab |
| Extend a selection | Shift-click or drag |
| Add a line inside a cell | Shift+Enter |
| Copy, cut or paste | Ctrl+C, Ctrl+X or Ctrl+V |
| Undo or redo | Ctrl+Z or Ctrl+Y |
| Find and replace | Ctrl+F |
| Create, open or save a project | Ctrl+N, Ctrl+O or Ctrl+S |

If your browser reserves a shortcut, use the corresponding menu action.

## Example projects

[**Studio renovation budget**](examples/studio-budget.tabutex) shows how a CHF 150 saving on equipment offsets a CHF 80 overrun on room treatment. The project finishes CHF 70 under budget.

![Studio budget with indented expenses, colour-coded balances and a dark teal total row](assets/studio-budget.png)

The shaded rows show category totals. Indented items explain each subtotal. Dotted rules separate expenses, a dashed line marks the balance column, and a heavier rule sets off the final total. Mint highlights savings and amber flags overruns. The signs also make the figures readable in greyscale.

Choose an example on the website or download a project and open it in either editor.

| Project | What to try |
| --- | --- |
| [Studio budget](examples/studio-budget.tabutex) | Compare row heights, font sizes, indentation and border styles. |
| [Measurements](examples/measurements.tabutex) | Align values and units, then change the horizontal rules. |
| [Coloured](examples/coloured.tabutex) | Explore a merged heading, coloured cells and dotted borders. |
| [Inline math](examples/inline-math.tabutex) | Mix text and formulas in the same sentence. |
| [Equations](examples/equations.tabutex) | Compare inline and display math. |

## Designing your table

- **Layout** controls row heights, column widths and spacing. Use **Properties** for padding, offsets and individual content blocks. A width or height of zero uses the natural size.
- **Merge** keeps the selected cells’ contents as separate blocks. **Unmerge** creates empty neighbouring cells. Use **Undo** to restore the original contents to their previous positions.
- **Insert** adds images, equations, lists or raw LaTeX. For lists, put each item on its own line and indent nested items with two spaces per level.
- **Borders** lets you draw, erase or pick a style. Dotted grey guides mark missing borders and disappear from the output.
- **Table** controls captions, labels, float placement and repeating headers or footers.

### Choosing a LaTeX environment

| Goal | Choose |
| --- | --- |
| A regular table | `tabular` |
| A specific width | `tabular*` for flexible spacing or `tabularx` for flexible columns |
| A floating table with flexible columns and a specified width | `table + tabularx` |
| A floating table | `table` or `table*` for a two-column span |
| A table that continues across pages | `longtable` or `longtblr` |
| Coloured, dashed or double rules | `tblr` from `tabularray` |

Use **Convert to tabularray** when prompted for advanced borders. For trimmed horizontal rules, use **booktabs**.

### In-text placement

Open **Table → In-text placement** to change the generated LaTeX immediately. New floats default to `H` (exactly here). TabuTeX includes `\usepackage{float}` in **Required packages** when needed.

Choose `h` for here if possible, `t` for the top of a page, `b` for the bottom or `p` for a float page. Combine them to allow several positions. For example, `!htbp` allows all four and relaxes LaTeX’s float limits.

For a captionless grid, choose **No float** to omit the surrounding `table` environment. Multipage tables cannot float.

### Math and custom LaTeX

In a **Text** block, wrap inline math in `$...$` or `\(...\)`. Type `\$` for a literal dollar sign. In an **Inline math** or **Display math** block, enter the expression directly.

The preview approximates TeX spacing and line breaks. Unsupported expressions may appear as source. **Raw LaTeX** passes commands through unchanged, so include any extra packages your commands require.

## Saving and exporting

Both editors open the same `.tabutex` project format. Save a copy before switching devices. Recovery snapshots are taken every 15 seconds while you have unsaved changes.

| | Browser | Linux desktop |
| --- | --- | --- |
| Editing and LaTeX generation | Local to your browser | Local to your computer |
| Moving a project with images | Export a portable ZIP | Choose **File → Collect project and assets** and keep the project and assets folder together |
| PDF, SVG and PNG | An explicit export sends the project and required assets to the Lunarnotes export service | Runs locally with Tectonic and Poppler |
| Recovery | Stored in the current browser profile | Stored in the user configuration directory |

For multipage tables, PDF keeps the pages together. SVG and PNG produce numbered images. Adjust PNG resolution in **Settings**. When copying LaTeX into an existing document, check image paths relative to your main `.tex` file.

## Install on Linux

### Arch Linux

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

### Run from source

Use current stable Rust, a C linker, OpenGL, libxkbcommon and a Wayland or X11 desktop. From the repository root, try the mixed text and math example.

```sh
export CARGO_TARGET_DIR="$HOME/rust_target"
cargo run --release --locked -- examples/inline-math.tabutex
```

## Development checks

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
