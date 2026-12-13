use crate::{
    ansi::{self, Cell, Face, Line},
    config::{spacing, Config},
};
use anyhow::{bail, Context, Result};
use regex::Regex;
use resvg::{tiny_skia, usvg};
use std::sync::OnceLock;
use syntect::{
    easy::HighlightLines,
    highlighting::{FontStyle, Theme, ThemeSet},
    parsing::SyntaxSet,
};
use unicode_width::UnicodeWidthChar;

const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/JetBrainsMono-Bold.ttf"),
    include_bytes!("../assets/JetBrainsMono-Italic.ttf"),
    include_bytes!("../assets/JetBrainsMono-BoldItalic.ttf"),
];
static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
static THEMES: OnceLock<ThemeSet> = OnceLock::new();
fn syntaxes() -> &'static SyntaxSet {
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}
fn theme_set() -> &'static ThemeSet {
    THEMES.get_or_init(ThemeSet::load_defaults)
}

pub fn languages() -> Vec<String> {
    syntaxes()
        .syntaxes()
        .iter()
        .map(|s| s.name.clone())
        .collect()
}
pub fn themes() -> Vec<String> {
    let mut names: Vec<_> = theme_set().themes.keys().cloned().collect();
    names.insert(0, "frost".into());
    names
}
fn theme(name: &str) -> Result<Theme> {
    if name == "frost" {
        let mut theme = theme_set().themes["base16-ocean.dark"].clone();
        theme.settings.background = Some(syntect::highlighting::Color {
            r: 11,
            g: 18,
            b: 32,
            a: 255,
        });
        theme.settings.foreground = Some(syntect::highlighting::Color {
            r: 226,
            g: 232,
            b: 240,
            a: 255,
        });
        return Ok(theme);
    }
    theme_set()
        .themes
        .get(name)
        .cloned()
        .with_context(|| format!("unknown theme {name:?}; use --list-themes"))
}
fn hex(c: syntect::highlighting::Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}
fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .fold(String::new(), |mut out, c| {
            out.push_str(match c {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '"' => "&quot;",
                '\'' => "&apos;",
                _ => {
                    out.push(c);
                    return out;
                }
            });
            out
        })
}

/// Portable outlined SVG and the logical image dimensions.
pub struct Image {
    pub svg: String,
    pub width: u32,
    pub height: u32,
    scale: f32,
}
impl Image {
    fn pixels(&self) -> Result<tiny_skia::Pixmap> {
        let tree = usvg::Tree::from_str(&self.svg, &usvg::Options::default())?;
        let w = (self.width as f32 * self.scale).ceil() as u32;
        let h = (self.height as f32 * self.scale).ceil() as u32;
        let mut pixmap = tiny_skia::Pixmap::new(w, h).context("cannot allocate image")?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(self.scale, self.scale),
            &mut pixmap.as_mut(),
        );
        Ok(pixmap)
    }
    pub fn png(&self) -> Result<Vec<u8>> {
        Ok(self.pixels()?.encode_png()?)
    }
    pub fn webp(&self) -> Result<Vec<u8>> {
        use image::ImageEncoder;
        let p = self.pixels()?;
        let rgba: Vec<u8> = p
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        let mut out = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut out).write_image(
            &rgba,
            p.width(),
            p.height(),
            image::ExtendedColorType::Rgba8,
        )?;
        Ok(out)
    }
}

fn redact(source: &str, config: &Config) -> Result<String> {
    let mut out = source.to_owned();
    if config.redact_secrets {
        for pattern in [
            r"\b(?:gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[A-Z0-9]{16})\b",
            r"(?i)\bBearer\s+[A-Za-z0-9._~+/=-]{12,}",
            r#"(?i)\b(?:api[_-]?key|password|secret|access[_-]?token)\s*[:=]\s*["']?[^\s"',;]{4,}"#,
        ] {
            out = Regex::new(pattern)?
                .replace_all(&out, "[REDACTED]")
                .into_owned();
        }
    }
    for pattern in &config.redact {
        if pattern.len() > 4096 {
            bail!("redaction pattern exceeds 4096 bytes");
        }
        out = Regex::new(pattern)
            .context("invalid redaction regex")?
            .replace_all(&out, "[REDACTED]")
            .into_owned();
    }
    Ok(out)
}

/// Render source code or an ANSI transcript without invoking a browser or shell.
/// Input is limited to 1 MiB, 2,000 lines and a 32-megapixel raster canvas.
pub fn render(source: &str, language_hint: Option<&str>, config: &Config) -> Result<Image> {
    config.validate()?;
    if source.len() > 1_048_576 {
        bail!("input exceeds 1 MiB");
    }
    let decoded = ansi::parse(source);
    if decoded.len() > 2000 {
        bail!("input exceeds 2000 lines");
    }
    let plain = decoded
        .iter()
        .map(ansi::plain)
        .collect::<Vec<_>>()
        .join("\n");
    let clean = redact(&plain, config)?;
    let theme = theme(&config.theme)?;
    let fg = theme
        .settings
        .foreground
        .map(hex)
        .unwrap_or_else(|| "#e2e8f0".into());
    let bg = config
        .background
        .clone()
        .or_else(|| theme.settings.background.map(hex))
        .unwrap_or_else(|| "#0b1220".into());
    let language = config
        .language
        .as_deref()
        .or(language_hint)
        .unwrap_or("text");
    let is_plain = matches!(
        language.to_lowercase().as_str(),
        "text" | "txt" | "plain" | "ansi"
    );
    let mut lines: Vec<Line>;
    if is_plain {
        lines = if clean == plain {
            decoded
        } else {
            ansi::parse(&clean)
        };
    } else {
        let ss = syntaxes();
        let syntax = ss
            .find_syntax_by_token(language)
            .or_else(|| ss.find_syntax_by_extension(language))
            .or_else(|| {
                ss.syntaxes()
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case(language))
            });
        let syntax = match syntax {
            Some(s) => s,
            None if config.language.is_none() => ss.find_syntax_plain_text(),
            None => bail!("unknown language {language:?}; use --list-languages"),
        };
        let mut highlighter = HighlightLines::new(syntax, &theme);
        lines = Vec::new();
        for line in clean.split('\n') {
            let mut cells = Vec::new();
            for (style, text) in highlighter.highlight_line(&format!("{line}\n"), ss)? {
                let face = Face {
                    fg: Some(hex(style.foreground)),
                    bold: style.font_style.contains(FontStyle::BOLD),
                    italic: style.font_style.contains(FontStyle::ITALIC),
                    underline: style.font_style.contains(FontStyle::UNDERLINE),
                    ..Face::default()
                };
                for c in text.chars().filter(|c| *c != '\n') {
                    cells.push(Cell {
                        text: c.to_string(),
                        columns: c.width().unwrap_or(0),
                        face: face.clone(),
                    });
                }
            }
            lines.push(cells);
        }
    }
    if config.wrap > 0 {
        lines = lines
            .into_iter()
            .flat_map(|line| {
                let mut result = Vec::new();
                let mut part = Vec::new();
                let mut width = 0;
                for cell in line {
                    if width + cell.columns > config.wrap && !part.is_empty() {
                        result.push(std::mem::take(&mut part));
                        width = 0;
                    }
                    width += cell.columns;
                    part.push(cell);
                }
                result.push(part);
                result
            })
            .collect();
    }
    if lines.len() > 2000 {
        bail!("wrapped input exceeds 2000 lines");
    }
    let [pt, pr, pb, pl] = spacing(&config.padding)?;
    let [mt, mr, mb, ml] = spacing(&config.margin)?;
    let cw = config.font.size * 0.6;
    let lh = config.font.size * config.line_height;
    let gutter = if config.show_line_numbers {
        (lines.len().to_string().len() + 2) as f32 * cw
    } else {
        0.0
    };
    let header = if config.window { 36.0 } else { 0.0 };
    let columns = lines
        .iter()
        .map(|l| l.iter().map(|c| c.columns).sum::<usize>())
        .max()
        .unwrap_or(0);
    let panel_w = config
        .width
        .unwrap_or((pl + pr + gutter + columns as f32 * cw).max(200.0));
    let panel_h = config
        .height
        .unwrap_or(pt + pb + header + lines.len().max(1) as f32 * lh);
    let width = (ml + panel_w + mr).ceil() as u32;
    let height = (mt + panel_h + mb).ceil() as u32;
    let rw = (width as f32 * config.scale).ceil() as u64;
    let rh = (height as f32 * config.scale).ceil() as u64;
    if width > 8192 || height > 8192 || rw * rh > 32_000_000 {
        bail!("image exceeds 8192 logical pixels or 32 megapixels; wrap or select fewer lines");
    }
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs><clipPath id="code"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath>"#,
        ml + pl,
        mt + header + pt,
        panel_w - pl - pr,
        panel_h - header - pt - pb
    );
    if panel_w <= pl + pr || panel_h <= header + pt + pb {
        bail!("image dimensions leave no space for content");
    }
    if config.shadow.blur > 0.0 {
        svg.push_str(&format!(r#"<filter id="shadow" x="-100%" y="-100%" width="300%" height="300%"><feDropShadow dx="{}" dy="{}" stdDeviation="{}" flood-opacity="0.45"/></filter>"#,config.shadow.x,config.shadow.y,config.shadow.blur/2.0));
    }
    svg.push_str(&format!(r#"</defs><rect width="100%" height="100%" fill="{}"/><rect x="{ml}" y="{mt}" width="{panel_w}" height="{panel_h}" rx="{}" fill="{bg}" stroke="{}" stroke-width="{}" {}/><g font-family="JetBrains Mono" font-size="{}" fill="{fg}">"#,config.canvas,config.border.radius,config.border.color,config.border.width,if config.shadow.blur>0.0 {r#"filter="url(#shadow)""#}else{""},config.font.size));
    if config.window {
        for (i, color) in ["#ff5f57", "#febc2e", "#28c840"].iter().enumerate() {
            svg.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="5" fill="{color}"/>"#,
                ml + 20.0 + i as f32 * 18.0,
                mt + 20.0
            ));
        }
        svg.push_str(&format!(
            r##"<text x="{}" y="{}" font-size="12" fill="#94a3b8">{}</text>"##,
            ml + 82.0,
            mt + 24.0,
            escape(&config.title)
        ));
    }
    svg.push_str(r#"<g clip-path="url(#code)">"#);
    for (i, line) in lines.iter().enumerate() {
        let y = mt + header + pt + i as f32 * lh + config.font.size;
        if config.show_line_numbers {
            svg.push_str(&format!(
                r##"<text x="{}" y="{y}" fill="#64748b">{:>digits$}</text>"##,
                ml + pl,
                i + 1,
                digits = lines.len().to_string().len()
            ));
        }
        let mut x = ml + pl + gutter;
        // Group equal styles so large files do not create one SVG node per character.
        let mut index = 0;
        while index < line.len() {
            let face = &line[index].face;
            let mut text = String::new();
            let mut columns = 0;
            while index < line.len() && &line[index].face == face {
                text.push_str(&line[index].text);
                columns += line[index].columns;
                index += 1;
            }
            let foreground = face.fg.as_deref().unwrap_or(&fg);
            let background = face.bg.as_deref().unwrap_or(&bg);
            let (foreground, background) = if face.inverse {
                (background, foreground)
            } else {
                (foreground, background)
            };
            if face.bg.is_some() || face.inverse {
                svg.push_str(&format!(
                    r#"<rect x="{x}" y="{}" width="{}" height="{lh}" fill="{background}"/>"#,
                    y - config.font.size,
                    columns as f32 * cw
                ));
            }
            svg.push_str(&format!(r#"<text x="{x}" y="{y}" fill="{foreground}" xml:space="preserve" {} {} {}>{}</text>"#,if face.bold {r#"font-weight="bold""#}else{""},if face.italic {r#"font-style="italic""#}else{""},if face.underline {r#"text-decoration="underline""#}else{""},escape(&text)));
            x += columns as f32 * cw;
        }
    }
    svg.push_str("</g></g></svg>");
    let mut options = usvg::Options::default();
    for font in FONTS {
        options.fontdb_mut().load_font_data(font.to_vec());
    }
    let tree = usvg::Tree::from_str(&svg, &options)?;
    let mut outlined = tree.to_string(&usvg::WriteOptions::default());
    let root = outlined.find("<svg").context("missing SVG root")?;
    let insert = root + outlined[root..].find('>').context("invalid SVG root")? + 1;
    outlined.insert_str(
        insert,
        &format!(
            "<title>{}</title><desc>{}</desc>",
            escape(&config.title),
            escape(&clean)
        ),
    );
    Ok(Image {
        svg: outlined,
        width,
        height,
        scale: config.scale,
    })
}
