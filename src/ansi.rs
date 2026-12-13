use unicode_width::UnicodeWidthChar;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Face {
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}
#[derive(Clone, Debug)]
pub struct Cell {
    pub text: String,
    pub face: Face,
    pub columns: usize,
}
pub type Line = Vec<Cell>;

fn palette(index: u16) -> String {
    const BASE: [&str; 16] = [
        "#111827", "#ef4444", "#22c55e", "#eab308", "#3b82f6", "#a855f7", "#06b6d4", "#e5e7eb",
        "#64748b", "#f87171", "#4ade80", "#fde047", "#60a5fa", "#c084fc", "#67e8f9", "#ffffff",
    ];
    if index < 16 {
        return BASE[index as usize].into();
    }
    if index < 232 {
        let n = index - 16;
        let level = |v| if v == 0 { 0 } else { 55 + 40 * v };
        return format!(
            "#{:02x}{:02x}{:02x}",
            level(n / 36),
            level(n / 6 % 6),
            level(n % 6)
        );
    }
    let gray = 8 + 10 * (index.min(255) - 232);
    format!("#{gray:02x}{gray:02x}{gray:02x}")
}

fn sgr(face: &mut Face, raw: &str) {
    let args: Vec<u16> = raw.split(';').map(|s| s.parse().unwrap_or(0)).collect();
    let mut i = 0;
    while i < args.len() {
        let n = args[i];
        match n {
            0 => *face = Face::default(),
            1 => face.bold = true,
            3 => face.italic = true,
            4 => face.underline = true,
            7 => face.inverse = true,
            22 => face.bold = false,
            23 => face.italic = false,
            24 => face.underline = false,
            27 => face.inverse = false,
            30..=37 => face.fg = Some(palette(n - 30)),
            40..=47 => face.bg = Some(palette(n - 40)),
            90..=97 => face.fg = Some(palette(n - 90 + 8)),
            100..=107 => face.bg = Some(palette(n - 100 + 8)),
            39 => face.fg = None,
            49 => face.bg = None,
            38 | 48 => {
                let color = match args.get(i + 1) {
                    Some(5) if i + 2 < args.len() => {
                        i += 2;
                        Some(palette(args[i]))
                    }
                    Some(2) if i + 4 < args.len() => {
                        let c = format!(
                            "#{:02x}{:02x}{:02x}",
                            args[i + 2].min(255),
                            args[i + 3].min(255),
                            args[i + 4].min(255)
                        );
                        i += 4;
                        Some(c)
                    }
                    _ => None,
                };
                if n == 38 {
                    face.fg = color;
                } else {
                    face.bg = color;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// Decode a terminal transcript: SGR colors, OSC links, tabs, CR and backspace.
/// Cursor-positioned full-screen TUIs should first be captured with tmux capture-pane.
pub fn parse(input: &str) -> Vec<Line> {
    let mut lines = vec![Vec::new()];
    let mut face = Face::default();
    let mut cursor = 0usize;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                Some('[') => {
                    let mut parameters = String::new();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            if c == 'm' {
                                sgr(&mut face, &parameters);
                            }
                            if c == 'K' {
                                let line = lines.last_mut().unwrap();
                                if parameters == "2" {
                                    line.clear();
                                    line.resize_with(cursor, || Cell {
                                        text: " ".into(),
                                        face: Face::default(),
                                        columns: 1,
                                    });
                                } else if parameters.is_empty() || parameters == "0" {
                                    line.truncate(cursor);
                                }
                            }
                            break;
                        }
                        if parameters.len() < 128 {
                            parameters.push(c);
                        }
                    }
                }
                Some(']') | Some('P') | Some('_') | Some('^') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.peek() == Some(&'\\')) {
                            if c == '\x1b' {
                                chars.next();
                            }
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\n' => {
                lines.push(Vec::new());
                cursor = 0;
            }
            '\r' => cursor = 0,
            '\x08' => cursor = cursor.saturating_sub(1),
            '\t' => {
                let col: usize = lines
                    .last()
                    .unwrap()
                    .iter()
                    .take(cursor)
                    .map(|c: &Cell| c.columns)
                    .sum();
                for _ in 0..(4 - col % 4) {
                    put(lines.last_mut().unwrap(), &mut cursor, ' ', &face);
                }
            }
            c if !c.is_control() => put(lines.last_mut().unwrap(), &mut cursor, c, &face),
            _ => {}
        }
    }
    if input.ends_with('\n') && lines.len() > 1 {
        lines.pop();
    }
    lines
}

fn put(line: &mut Line, cursor: &mut usize, c: char, face: &Face) {
    let columns = c.width().unwrap_or(0);
    if columns == 0 && *cursor > 0 {
        line[*cursor - 1].text.push(c);
        return;
    }
    let cell = Cell {
        text: c.to_string(),
        face: face.clone(),
        columns,
    };
    if *cursor < line.len() {
        line[*cursor] = cell;
    } else {
        line.push(cell);
    }
    *cursor += 1;
}

pub fn plain(line: &Line) -> String {
    line.iter().map(|c| c.text.as_str()).collect()
}
