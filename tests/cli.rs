use std::io::Write;
use std::process::{Command, Output, Stdio};

const SAMPLE: &[u8] = include_bytes!("../bench/sample.md");
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/bench/sample.md");

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumd"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Err(err) = child.stdin.take().unwrap().write_all(input) {
        // An explicit file can finish before the unused pipe is written.
        assert_eq!(err.kind(), std::io::ErrorKind::BrokenPipe);
    }
    child.wait_with_output().unwrap()
}

fn read(args: &[&str], input: &[u8]) -> String {
    let output = run(args, input);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn file_stdin_and_redirected_pager_agree() {
    let expected = include_str!("snapshots/wide.txt");
    assert_eq!(read(&[FILE], b"ignore this pipe"), expected);
    assert_eq!(read(&[], SAMPLE), expected);
    assert_eq!(read(&["-p", "-"], SAMPLE), expected);
    assert_eq!(read(&["-"], b""), "");
}

#[test]
fn narrow_snapshots() {
    assert_eq!(
        read(&["-w", "24", FILE], b""),
        include_str!("snapshots/grid.txt")
    );
    assert_eq!(
        read(&["-w", "12", "-"], SAMPLE),
        include_str!("snapshots/fields.txt").replace('␠', " ")
    );
}

#[test]
fn colored_snapshot() {
    let ansi = read(
        &["-s", "dark", "-w", "20"],
        "# 夜读\n\n> **茶** 和 `x`\n".as_bytes(),
    );
    assert_eq!(
        ansi.replace('\x1b', "<ESC>"),
        include_str!("snapshots/dark.txt")
    );
}

#[test]
fn invalid_input_fails_without_printing_markdown() {
    for (args, input) in [
        (vec!["-"], &[0xff][..]),
        (vec!["-w", "0"], &[]),
        (vec!["."], &[]),
        (vec!["missing-file.md"], &[]),
        (vec!["https://example.org/doc.md"], &[]),
    ] {
        let result = run(&args, input);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}

#[test]
fn utf8_bom_windows_newlines_and_truncated_fence() {
    let input = "\u{feff}# 终端\r\n\r\n```txt\r\n中\tA\r\n尾";
    assert_eq!(
        read(&["-s", "plain", "-"], input.as_bytes()),
        "# 终端\n\n┃ 中  A\n┃ 尾\n"
    );
}

#[test]
fn range_limits_and_plain_mode_have_deterministic_output() {
    assert!(!run(&["--width", "65536"], b"").status.success());
    assert_eq!(read(&["--width", "65535"], "👩‍💻".as_bytes()), "👩‍💻\n");
    assert_eq!(
        read(&["--width", "1"], "中e\u{301}".as_bytes()),
        "�\ne\u{301}\n"
    );
    let raw = read(&["-s", "plain"], b"\x1b[2J\x07\r\n\r\n`\x1b[31m`");
    assert!(!raw.contains(['\x1b', '\x07', '\r']));
}

#[cfg(unix)]
#[test]
fn non_regular_file_is_rejected() {
    let output = run(&["/dev/null"], b"");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("regular file"));
}

#[test]
fn closed_stdout_is_a_normal_early_exit() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumd"))
        .args(["-w", "1", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    child.stdin.take().unwrap().write_all(SAMPLE).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
}
