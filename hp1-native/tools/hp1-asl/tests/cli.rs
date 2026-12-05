use std::fs;
use std::process::Command;

fn setup() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let table = dir.path().join("table.tsv");
    fs::write(
        &table,
        "opcode\textra_words\thandler_address\tname\tstatus\n\
         0x000\t0\t0x100\tempty\timplemented\n\
         0x002\t1\t0x200\tskip\tdocumented\n",
    )
    .unwrap();
    let bytecode = dir.path().join("script.bin");
    let words = [0u32, 0x0000_00FF, 0x0000_0002, 0x1234_5678];
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    fs::write(&bytecode, bytes).unwrap();
    (dir, table, bytecode)
}

#[test]
fn cli_disasm_reports_known_and_unknown() {
    let (_dir, table, bytecode) = setup();
    let out = Command::new(env!("CARGO_BIN_EXE_hp1-asl"))
        .args([
            "disasm",
            bytecode.to_str().unwrap(),
            "--table",
            table.to_str().unwrap(),
            "--base",
            "0x80010000",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("empty"));
    assert!(stdout.contains("OP_0x00FF"));
    assert!(stdout.contains("skip"));
    assert!(stdout.contains("0x80010000"));
}

#[test]
fn cli_disasm_strict_fails_on_unknown() {
    let (_dir, table, bytecode) = setup();
    let out = Command::new(env!("CARGO_BIN_EXE_hp1-asl"))
        .args([
            "disasm",
            bytecode.to_str().unwrap(),
            "--table",
            table.to_str().unwrap(),
            "--strict",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("0x00FF"));
}

#[test]
fn cli_table_summarizes() {
    let (_dir, table, _bytecode) = setup();
    let out = Command::new(env!("CARGO_BIN_EXE_hp1-asl"))
        .args(["table", table.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("opcodes: 2"));
    assert!(stdout.contains("implemented: 1"));
}

#[test]
fn cli_disasm_start_word_skips_header() {
    let (_dir, table, bytecode) = setup();
    let out = Command::new(env!("CARGO_BIN_EXE_hp1-asl"))
        .args([
            "disasm",
            bytecode.to_str().unwrap(),
            "--table",
            table.to_str().unwrap(),
            "--start-word",
            "1",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("empty"));
    assert!(stdout.contains("OP_0x00FF"));
}

#[test]
fn cli_disasm_scan_finds_code_start() {
    let dir = tempfile::tempdir().unwrap();
    let table = dir.path().join("table.tsv");
    fs::write(&table, "opcode\textra_words\tname\n0x000\t0\tempty\n").unwrap();
    let bytecode = dir.path().join("script.bin");
    let mut words = vec![0xFFFF_FFFFu32, 0xFFFF_FFFE];
    words.extend(std::iter::repeat_n(0u32, 8));
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    fs::write(&bytecode, bytes).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_hp1-asl"))
        .args([
            "disasm",
            bytecode.to_str().unwrap(),
            "--table",
            table.to_str().unwrap(),
            "--scan",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("best_start_word=2"));
}
