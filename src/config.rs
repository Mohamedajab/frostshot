use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

/// Screenshot appearance. All dimensions are logical pixels; scale controls raster resolution.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub theme: String,
    pub background: Option<String>,
    pub canvas: String,
    pub padding: Vec<f32>,
    pub margin: Vec<f32>,
    pub window: bool,
    pub border: Border,
    pub shadow: Shadow,
    pub font: Font,
    pub line_height: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub scale: f32,
    pub show_line_numbers: bool,
    pub wrap: usize,
    pub title: String,
    pub language: Option<String>,
    pub redact_secrets: bool,
    pub redact: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Border {
    pub radius: f32,
    pub width: f32,
    pub color: String,
}
impl Default for Border {
    fn default() -> Self {
        Self {
            radius: 12.0,
            width: 1.0,
            color: "#334155".into(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shadow {
    pub blur: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for Shadow {
    fn default() -> Self {
        Self {
            blur: 16.0,
            x: 0.0,
            y: 8.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Font {
    pub size: f32,
}
impl Default for Font {
    fn default() -> Self {
        Self { size: 16.0 }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "frost".into(),
            background: None,
            canvas: "#111827".into(),
            padding: vec![28.0],
            margin: vec![48.0],
            window: true,
            border: Border::default(),
            shadow: Shadow::default(),
            font: Font::default(),
            line_height: 1.6,
            width: None,
            height: None,
            scale: 2.0,
            show_line_numbers: false,
            wrap: 0,
            title: String::new(),
            language: None,
            redact_secrets: false,
            redact: Vec::new(),
        }
    }
}

impl Config {
    pub fn base() -> Self {
        Self {
            margin: vec![0.0],
            window: false,
            shadow: Shadow {
                blur: 0.0,
                x: 0.0,
                y: 0.0,
            },
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<()> {
        spacing(&self.padding)?;
        spacing(&self.margin)?;
        for (name, value, min, max) in [
            ("font.size", self.font.size, 6.0, 96.0),
            ("line_height", self.line_height, 1.0, 4.0),
            ("scale", self.scale, 0.25, 4.0),
            ("border.radius", self.border.radius, 0.0, 256.0),
            ("border.width", self.border.width, 0.0, 20.0),
            ("shadow.blur", self.shadow.blur, 0.0, 100.0),
            ("shadow.x", self.shadow.x, -100.0, 100.0),
            ("shadow.y", self.shadow.y, -100.0, 100.0),
        ] {
            if !value.is_finite() || value < min || value > max {
                bail!("{name} must be between {min} and {max}");
            }
        }
        for (name, value) in [("width", self.width), ("height", self.height)] {
            if value.is_some_and(|v| !v.is_finite() || !(32.0..=8192.0).contains(&v)) {
                bail!("{name} must be between 32 and 8192 pixels");
            }
        }
        for value in [&self.canvas, &self.border.color]
            .into_iter()
            .chain(self.background.iter())
        {
            color(value)?;
        }
        if self.title.len() > 200 {
            bail!("title must be at most 200 bytes");
        }
        if self.wrap > 1000 {
            bail!("wrap must be at most 1000 columns");
        }
        Ok(())
    }
}

pub fn spacing(values: &[f32]) -> Result<[f32; 4]> {
    if values
        .iter()
        .any(|v| !v.is_finite() || !(0.0..=512.0).contains(v))
    {
        bail!("spacing must be between 0 and 512 pixels");
    }
    match values {
        [v] => Ok([*v; 4]),
        [v, h] => Ok([*v, *h, *v, *h]),
        [t, r, b, l] => Ok([*t, *r, *b, *l]),
        _ => bail!("spacing requires 1, 2, or 4 comma-separated values"),
    }
}

pub fn color(value: &str) -> Result<()> {
    if value == "transparent"
        || (matches!(value.len(), 4 | 7 | 9)
            && value.starts_with('#')
            && value[1..].bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Ok(());
    }
    bail!("invalid color {value:?}; use #RGB, #RRGGBB, #RRGGBBAA or transparent")
}
