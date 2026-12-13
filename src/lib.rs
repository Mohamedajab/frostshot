//! Offline code and terminal image generation.
//!
//! ```
//! use frostshot::{render, Config};
//! let image = render("fn main() { println!(\"Hello\"); }", Some("rs"), &Config::default())?;
//! assert!(image.svg.contains("<svg"));
//! # Ok::<(), anyhow::Error>(())
//! ```
pub mod ansi;
pub mod config;
mod render;

pub use config::Config;
pub use render::{languages, render, themes, Image};
