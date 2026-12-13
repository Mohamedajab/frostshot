# Frostshot

**Turn code and terminal output into images worth sharing.**

A Rust library and CLI for creating sharp SVG, PNG and lossless WebP screenshots, entirely offline. Syntax highlighting, ANSI colors, window frames and a bundled JetBrains Mono font work without a browser, account or installed font.

![Rust duration formatting, rendered by Frostshot](https://raw.githubusercontent.com/Mohamedajab/frostshot/main/examples/hero.png)

[![CI](https://github.com/Mohamedajab/frostshot/actions/workflows/main.yml/badge.svg)](https://github.com/Mohamedajab/frostshot/actions/workflows/main.yml)
[crates.io](https://crates.io/crates/frostshot) · [API docs](https://docs.rs/frostshot) · [Releases](https://github.com/Mohamedajab/frostshot/releases) · [Examples](examples) · [Report a bug](https://github.com/Mohamedajab/frostshot/issues)

## Install

Download a binary from [Releases](https://github.com/Mohamedajab/frostshot/releases), or build with a current stable Rust toolchain:

```sh
cargo install frostshot --locked
```

## Make your first image

```sh
frostshot src/main.rs -o code.png --title main.rs --line-numbers
frostshot src/main.rs -o code.svg --theme InspiredGitHub --base
frostshot src/main.rs -o code.webp --lines 5,25 --wrap 80
```

Pipe a command's output into an image. Ask the command to emit color when piping if it supports that option:

```sh
cargo test --color always 2>&1 | frostshot --language ansi -o tests.png
git -c color.ui=always diff | frostshot --language ansi -o diff.svg
```

SVG text is converted to vector paths, so recipients do not need the font. SVG also includes a plain-text description of the input transcript for accessibility, including content clipped by fixed dimensions. PNG and WebP use a 2× pixel scale by default; `--scale 1` produces a smaller image.

## Redact before sharing

```sh
frostshot logs.txt -o logs.png --redact-secrets
frostshot config.txt -o config.svg --redact 'private@example\.com'
```

`--redact-secrets` masks common GitHub tokens, AWS access key IDs, bearer tokens and password/key assignments. Repeated `--redact` expressions replace entire matches. Redaction happens after ANSI decoding and before highlighting, including in the SVG description. If redaction changes an ANSI transcript, terminal colors are removed from that transcript. Pattern matching cannot find every secret: review the result before sharing. Titles are supplied separately and are not redacted.

## Customize

```sh
frostshot --list-themes
frostshot --list-languages
frostshot --dump-config > frostshot.json
frostshot main.rs --config frostshot.json --title 'A small Rust tool' -o demo.png
```

CLI options override JSON settings. Unknown JSON fields are rejected. Useful options:

| Option | Effect |
| --- | --- |
| `--theme NAME` | Frost, or any bundled Syntect theme |
| `--language NAME` | Language name or extension; `ansi` preserves terminal colors |
| `--title TEXT` | Window title |
| `--base` | Minimal frame, no window controls or outer margin |
| `--no-window` | Hide window controls |
| `--line-numbers` | Number rendered lines, starting at 1 |
| `--lines START,END` | Select an inclusive source range |
| `--wrap COLUMNS` | Wrap long lines by display width |
| `--padding 20,32` | CSS-style spacing: one, two or four pixel values |
| `--margin 48` | Space around the frame |
| `--font-size 18` | Font size in logical pixels |
| `--line-height 1.6` | Line height multiplier |
| `--width 900 --height 500` | Fixed frame dimensions; content is clipped |
| `--background '#0b1220'` | Code frame color |
| `--canvas transparent` | Outer canvas color |
| `--scale 2` | Raster resolution multiplier; SVG stays vector |
| `--format svg -o -` | Write to stdout |
| `--force` | Replace an existing image |

JSON additionally exposes border radius, border color/width, and shadow blur/offset. `--base` selects defaults only when no JSON file is supplied. `frostshot --help` lists the complete interface.

## Use as a library

```toml
[dependencies]
frostshot = "0.1"
```

```rust
use frostshot::{render, Config};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config {
        title: "main.rs".into(),
        show_line_numbers: true,
        ..Config::default()
    };
    let image = render("fn main() {}", Some("rs"), &config)?;
    std::fs::write("code.svg", &image.svg)?;
    std::fs::write("code.png", image.png()?)?;
    std::fs::write("code.webp", image.webp()?)?;
    Ok(())
}
```

The hero demonstrates [pretty-ms-rs](https://github.com/Mohamedajab/pretty-ms-rs), a companion Rust library and CLI that turns milliseconds into readable durations such as `1h 2m 3.4s`, with exact decimal input and colon notation.

## Scope

Frostshot is a focused Rust port of the code/terminal-to-image workflow. It does not implement Freeze's interactive editor, command execution or full-screen terminal emulation. Pipe command output, or capture a TUI's visible pane before rendering. ANSI support covers standard 16/256/truecolor SGR styles, OSC removal, tabs, carriage returns and backspace; cursor-addressed terminal screens are outside its scope. The bundled font covers its own character set; emoji and unsupported scripts can appear as missing glyphs.

Input is UTF-8, capped at 1 MiB and 2,000 rendered lines. Images are capped at 8,192 logical pixels per dimension and 32 megapixels after scaling. These limits bound image allocations, not execution time for every syntax grammar. All processing stays local. Existing destinations require `--force`; source and config files are protected from replacement.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

MIT licensed; see [LICENSE](LICENSE). The bundled font is distributed under the [SIL Open Font License](assets/OFL.txt).
