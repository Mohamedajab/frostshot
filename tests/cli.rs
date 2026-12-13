use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frostshot"))
}

#[test]
fn stdin_and_file_output_with_overwrite_protection() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("demo.rs");
    let output = dir.path().join("image.svg");
    fs::write(&source, "fn main() {}\n").unwrap();
    let result = cli().arg(&source).arg("-o").arg(&output).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let before = fs::read(&output).unwrap();
    assert!(!cli()
        .arg(&source)
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read(&output).unwrap(), before);
    assert!(cli()
        .arg(&source)
        .arg("-o")
        .arg(&output)
        .arg("--force")
        .output()
        .unwrap()
        .status
        .success());
    assert!(!cli()
        .arg(&source)
        .arg("-o")
        .arg(&source)
        .arg("--force")
        .arg("--format=svg")
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read_to_string(&source).unwrap(), "fn main() {}\n");
    let mut child = cli()
        .args(["-o", "-", "--redact", "secret"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"secret").unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("[REDACTED]"));
}

#[test]
fn configuration_ranges_and_invalid_input() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.json");
    fs::write(&config, r#"{"scale":1,"title":"from config"}"#).unwrap();
    let result = cli()
        .arg("--config")
        .arg(&config)
        .args(["--title", "override", "--dump-config"])
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["title"], "override");
    assert_eq!(value["scale"], 1.0);
    let source = dir.path().join("file.txt");
    fs::write(&source, "one\ntwo\nthree\n").unwrap();
    let result = cli()
        .arg(&source)
        .args(["--lines", "2,2", "-o", "-"])
        .output()
        .unwrap();
    let svg = String::from_utf8(result.stdout).unwrap();
    assert!(result.status.success());
    assert!(svg.contains("<desc>two</desc>"));
    assert!(!cli()
        .arg(&source)
        .args(["--lines", "0,2", "-o", "-"])
        .output()
        .unwrap()
        .status
        .success());
    assert!(!cli()
        .arg(&source)
        .args(["--language", "not-a-language", "-o", "-"])
        .output()
        .unwrap()
        .status
        .success());
}
