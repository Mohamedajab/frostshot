use frostshot::{ansi, render, Config};

#[test]
fn ansi_colors_and_transcript_controls() {
    let lines=ansi::parse("old\rnew\x1b[K\n\x1b[31mred\x1b[0m \x1b[38;5;196m256\x1b[38;2;1;2;3mrgb\n\x1b]8;;https://example.com\x07link\x1b]8;;\x07\tX\x08Y\n");
    assert_eq!(lines.len(), 3);
    assert_eq!(ansi::plain(&lines[0]), "new");
    assert_eq!(lines[1][0].face.fg.as_deref(), Some("#ef4444"));
    assert_eq!(lines[1][4].face.fg.as_deref(), Some("#ff0000"));
    assert_eq!(lines[1][7].face.fg.as_deref(), Some("#010203"));
    assert_eq!(ansi::plain(&lines[2]), "link    Y");
    assert_eq!(ansi::plain(&ansi::parse("abc\x1b[2Kx")[0]), "   x");
}

#[test]
fn portable_deterministic_svg_and_escaped_metadata() {
    let config = Config {
        language: Some("rs".into()),
        title: "<&\" demo".into(),
        ..Config::base()
    };
    let source = "fn main() { println!(\"<script>alert(1)</script>\"); }";
    let a = render(source, None, &config).unwrap();
    assert_eq!(a.svg, render(source, None, &config).unwrap().svg);
    let doc = roxmltree::Document::parse(&a.svg).unwrap();
    assert!(doc.descendants().any(|n| n.has_tag_name("path")));
    assert!(!doc
        .descendants()
        .any(|n| n.has_tag_name("text") || n.has_tag_name("script") || n.has_tag_name("image")));
    let description = doc
        .descendants()
        .find(|n| n.has_tag_name("desc"))
        .unwrap()
        .text()
        .unwrap();
    assert_eq!(description, source);
}

#[test]
fn redaction_covers_metadata_and_ansi_split_tokens() {
    let c = Config {
        redact_secrets: true,
        redact: vec!["private@example\\.com".into()],
        ..Config::base()
    };
    let image = render(
        "password=ultra\x1b[31msecret\x1b[0m\nprivate@example.com",
        Some("ansi"),
        &c,
    )
    .unwrap();
    assert!(!image.svg.contains("ultrasecret"));
    assert!(!image.svg.contains("private@example.com"));
    let doc = roxmltree::Document::parse(&image.svg).unwrap();
    assert_eq!(
        doc.descendants()
            .find(|n| n.has_tag_name("desc"))
            .unwrap()
            .text(),
        Some("[REDACTED]\n[REDACTED]")
    );
}

#[test]
fn png_and_webp_have_real_pixels_and_expected_dimensions() {
    let c = Config {
        scale: 1.0,
        ..Config::base()
    };
    let image = render("Hello, Rust!", None, &c).unwrap();
    let png = image.png().unwrap();
    let pixels = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    assert_eq!(
        (pixels.width(), pixels.height()),
        (image.width, image.height)
    );
    assert!(pixels.pixels().iter().any(|p| *p != pixels.pixels()[0]));
    let webp = image.webp().unwrap();
    let decoded = image::load_from_memory_with_format(&webp, image::ImageFormat::WebP).unwrap();
    assert_eq!(
        (decoded.width(), decoded.height()),
        (image.width, image.height)
    );
    assert_eq!(
        decoded.to_rgba8().into_raw(),
        pixels
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn rejects_invalid_config_and_oversized_images() {
    use frostshot::config::spacing;
    assert_eq!(spacing(&[2.0, 4.0]).unwrap(), [2.0, 4.0, 2.0, 4.0]);
    assert!(spacing(&[1.0, 2.0, 3.0]).is_err());
    assert!(serde_json::from_str::<Config>(r#"{"typo":true}"#).is_err());
    for c in [
        Config {
            scale: f32::NAN,
            ..Config::default()
        },
        Config {
            canvas: "url(https://example.com)".into(),
            ..Config::default()
        },
        Config {
            width: Some(8192.0),
            height: Some(8192.0),
            ..Config::default()
        },
        Config {
            language: Some("unknown-language".into()),
            ..Config::default()
        },
        Config {
            redact: vec!["[".into()],
            ..Config::default()
        },
    ] {
        assert!(render("hello", None, &c).is_err());
    }
    assert!(render(&"x".repeat(1_048_577), None, &Config::default()).is_err());
    assert!(render(&"x\n".repeat(2001), None, &Config::default()).is_err());
}

#[test]
fn wrapping_and_light_theme_work() {
    let c = Config {
        wrap: 3,
        theme: "InspiredGitHub".into(),
        show_line_numbers: true,
        ..Config::base()
    };
    let wrapped = render("abcdefgh", None, &c).unwrap();
    let single = render("abc", None, &c).unwrap();
    assert!(wrapped.height > single.height);
}
