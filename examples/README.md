# Reproduce the screenshots

From the repository root:

```sh
frostshot examples/hero.rs --title 'pretty-ms-rs · readable time, exact decimals' --line-numbers -o examples/hero.png
frostshot examples/hero.rs --title 'pretty-ms-rs · readable time, exact decimals' --line-numbers -o examples/hero.svg
```

`hero.rs` uses the separate `pretty-ms-rs` crate. To run it, add that crate to a separate Cargo project with `cargo add pretty-ms-rs`; it is a screenshot input, not a compiled example of Frostshot's API.
