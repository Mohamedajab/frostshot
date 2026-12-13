use anyhow::{bail, Context, Result};
use clap::Parser;
use frostshot::{languages, render, themes, Config};
use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
};

#[derive(Parser)]
#[command(
    version,
    about = "Turn code and ANSI terminal output into portable SVG, PNG and WebP images"
)]
struct Args {
    /// UTF-8 source file, or - for standard input
    #[arg(default_value = "-")]
    input: PathBuf,
    /// Destination image; - writes to stdout (SVG by default)
    #[arg(short, long, default_value = "out.png")]
    output: PathBuf,
    /// Override the output extension: svg, png, webp
    #[arg(long, value_parser=["svg","png","webp"])]
    format: Option<String>,
    /// Syntax name or extension; ansi preserves terminal colors
    #[arg(short, long)]
    language: Option<String>,
    #[arg(short, long)]
    theme: Option<String>,
    #[arg(long)]
    title: Option<String>,
    /// JSON configuration file
    #[arg(short, long)]
    config: Option<PathBuf>,
    /// Minimal frame without window controls or outer margin
    #[arg(long)]
    base: bool,
    #[arg(long)]
    no_window: bool,
    #[arg(short = 'n', long)]
    line_numbers: bool,
    /// First and last source lines, inclusive: 5,15 (or 5 for the remainder)
    #[arg(long)]
    lines: Option<String>,
    /// Wrap at this many display columns
    #[arg(short, long)]
    wrap: Option<usize>,
    #[arg(long)]
    font_size: Option<f32>,
    #[arg(long)]
    line_height: Option<f32>,
    #[arg(long)]
    scale: Option<f32>,
    #[arg(long)]
    width: Option<f32>,
    #[arg(long)]
    height: Option<f32>,
    /// CSS spacing: one, two or four comma-separated pixel values
    #[arg(long, value_delimiter = ',')]
    padding: Vec<f32>,
    #[arg(long, value_delimiter = ',')]
    margin: Vec<f32>,
    #[arg(long)]
    background: Option<String>,
    #[arg(long)]
    canvas: Option<String>,
    /// Replace common token and password patterns (review before sharing)
    #[arg(long)]
    redact_secrets: bool,
    /// Replace every match of a regex; repeat for multiple patterns
    #[arg(long)]
    redact: Vec<String>,
    /// Replace an existing destination
    #[arg(long)]
    force: bool,
    #[arg(long)]
    list_themes: bool,
    #[arg(long)]
    list_languages: bool,
    /// Print the effective JSON configuration without reading input
    #[arg(long)]
    dump_config: bool,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("frostshot: {error:#}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let a = Args::parse();
    if a.list_themes {
        println!("{}", themes().join("\n"));
        return Ok(());
    }
    if a.list_languages {
        println!("{}", languages().join("\n"));
        return Ok(());
    }
    let mut c = if let Some(path) = &a.config {
        if fs::metadata(path)?.len() > 65536 {
            bail!("config exceeds 64 KiB");
        }
        serde_json::from_str::<Config>(&fs::read_to_string(path)?)
            .context("invalid configuration")?
    } else if a.base {
        Config::base()
    } else {
        Config::default()
    };
    if a.no_window {
        c.window = false;
    }
    if a.line_numbers {
        c.show_line_numbers = true;
    }
    if a.redact_secrets {
        c.redact_secrets = true;
    }
    c.redact.extend(a.redact);
    if let Some(v) = a.language {
        c.language = Some(v);
    }
    if let Some(v) = a.theme {
        c.theme = v;
    }
    if let Some(v) = a.title {
        c.title = v;
    }
    if let Some(v) = a.background {
        c.background = Some(v);
    }
    if let Some(v) = a.canvas {
        c.canvas = v;
    }
    if let Some(v) = a.wrap {
        c.wrap = v;
    }
    if let Some(v) = a.font_size {
        c.font.size = v;
    }
    if let Some(v) = a.line_height {
        c.line_height = v;
    }
    if let Some(v) = a.scale {
        c.scale = v;
    }
    if let Some(v) = a.width {
        c.width = Some(v);
    }
    if let Some(v) = a.height {
        c.height = Some(v);
    }
    if !a.padding.is_empty() {
        c.padding = a.padding;
    }
    if !a.margin.is_empty() {
        c.margin = a.margin;
    }
    c.validate()?;
    if a.dump_config {
        println!("{}", serde_json::to_string_pretty(&c)?);
        return Ok(());
    }
    let mut input = String::new();
    if a.input == std::path::Path::new("-") {
        io::stdin().take(1_048_577).read_to_string(&mut input)?;
    } else {
        fs::File::open(&a.input)
            .with_context(|| format!("cannot open {}", a.input.display()))?
            .take(1_048_577)
            .read_to_string(&mut input)?;
    }
    if input.len() > 1_048_576 {
        bail!("input exceeds 1 MiB");
    }
    if let Some(range) = a.lines {
        let parts: Vec<_> = range.split(',').collect();
        if parts.is_empty() || parts.len() > 2 {
            bail!("--lines requires START or START,END");
        }
        let start: usize = parts[0].parse().context("invalid first line")?;
        let count = input.lines().count();
        let end = if parts.len() == 2 {
            parts[1].parse().context("invalid last line")?
        } else {
            count
        };
        if start == 0 || end < start || end > count {
            bail!("line range must be within 1..={count}");
        }
        input = input
            .lines()
            .skip(start - 1)
            .take(end - start + 1)
            .collect::<Vec<_>>()
            .join("\n");
    }
    let hint = a.input.extension().and_then(|s| s.to_str());
    let image = render(&input, hint, &c)?;
    let stdout = a.output == std::path::Path::new("-");
    let format = a
        .format
        .as_deref()
        .or_else(|| {
            if stdout {
                Some("svg")
            } else {
                a.output.extension().and_then(|s| s.to_str())
            }
        })
        .unwrap_or("png");
    let bytes = match format {
        "svg" => image.svg.into_bytes(),
        "png" => image.png()?,
        "webp" => image.webp()?,
        _ => bail!("output extension must be svg, png or webp"),
    };
    if stdout {
        io::stdout().lock().write_all(&bytes)?;
    } else {
        if a.output.exists() {
            let output = fs::canonicalize(&a.output)?;
            if fs::canonicalize(&a.input).is_ok_and(|p| p == output)
                || a.config
                    .as_ref()
                    .is_some_and(|p| fs::canonicalize(p).is_ok_and(|p| p == output))
            {
                bail!("destination would overwrite an input file");
            }
        }
        let mut options = fs::OpenOptions::new();
        options.write(true);
        if a.force {
            options.create(true).truncate(true);
        } else {
            options.create_new(true);
        }
        let mut file = options.open(&a.output).with_context(|| {
            format!(
                "cannot create {}; use --force to replace an existing image",
                a.output.display()
            )
        })?;
        file.write_all(&bytes)?;
        eprintln!(
            "Saved {} ({} × {} logical pixels)",
            a.output.display(),
            image.width,
            image.height
        );
    }
    Ok(())
}
