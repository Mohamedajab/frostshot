use pretty_ms::{format_milliseconds, Options};

fn main() -> Result<(), pretty_ms::InvalidMilliseconds> {
    let time = format_milliseconds("3723400", &Options::default())?;
    println!("Build finished in {time}");
    // Build finished in 1h 2m 3.4s

    let clock = Options {
        colon_notation: true,
        ..Options::default()
    };
    assert_eq!(format_milliseconds("95500", &clock)?, "1:35.5");
    Ok(())
}
