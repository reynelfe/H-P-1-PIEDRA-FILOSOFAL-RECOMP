mod common;

use common::{build, SynthOptions};
use hp1_disc::analyze::{Analysis, AnalyzeOptions};
use hp1_disc::dat_dir::PotterDir;
use hp1_disc::extract::{extract, ExtractOptions};
use hp1_disc::sfo::Sfo;
use hp1_disc::util::sha256_bytes;
use proptest::prelude::*;
use std::fs;
use std::process::Command;

fn opts() -> AnalyzeOptions {
    AnalyzeOptions {
        hash_source: true,
        hash_large: false,
        hash_members: false,
    }
}

#[test]
fn pbp_identifies_and_reads_iso() {
    let s = build(SynthOptions::default());
    let a = Analysis::build(&s.pbp, &opts()).unwrap();
    let m = &a.manifest;

    assert_eq!(m.identification.serial, "SLES-99999");
    assert_eq!(m.identification.region, "PAL");
    assert_eq!(
        m.identification.title.as_deref(),
        Some("Synthetic Test Disc")
    );
    assert_eq!(m.identification.executable, "SLES_999.99");
    assert_eq!(
        m.identification.main_executable.as_deref(),
        Some("TEST.GAM")
    );
    assert_eq!(m.disc.volume_id, "TEST_DISC");
    assert_eq!(m.disc.observed_sectors, 64);
    assert_eq!(m.disc.volume_space_sectors, 64);
    assert!(m.disc.complete);
    assert!(m.errors.is_empty());

    let archive = m.archive.as_ref().expect("archive");
    assert_eq!(archive.entry_count, 2);
    assert_eq!(archive.dat_size, 4096);
    assert_eq!(archive.dat_available, 4096);
    assert!(archive.members.iter().all(|x| x.available));

    let boot = m
        .disc
        .files
        .iter()
        .find(|f| f.path == "SLES_999.99")
        .unwrap();
    let exe = boot.psx_exe.as_ref().unwrap();
    assert_eq!(exe.entry, 0x103ddc);
    assert_eq!(exe.load_addr, 0x80100000);

    let main = m.disc.files.iter().find(|f| f.path == "TEST.GAM").unwrap();
    let exe = main.psx_exe.as_ref().unwrap();
    assert_eq!(exe.entry, 0x5b2c8);
    assert_eq!(exe.load_addr, 0x80010000);

    assert!(m.disc.files.iter().any(|f| f.path == "MOVIES/TEST.STR"));
    assert_eq!(a.dir.as_ref().unwrap().entries[0].name, "AMERICAN.BIN");
    assert_eq!(a.main_name.as_deref(), Some("TEST.GAM"));
}

#[test]
fn pbp_detects_incomplete_iso() {
    let s = build(SynthOptions {
        volume_space: 128,
        ..Default::default()
    });
    let a = Analysis::build(&s.pbp, &opts()).unwrap();
    assert!(!a.manifest.disc.complete);
    assert_eq!(a.manifest.disc.missing_sectors, 64);
    assert!(a
        .manifest
        .warnings
        .iter()
        .any(|w| w.contains("ISO incompleta")));
}

#[test]
fn pbp_detects_missing_members() {
    let s = build(SynthOptions {
        dat_size: 100_000,
        extra_member: Some((80_000, 2_000)),
        ..Default::default()
    });
    let a = Analysis::build(&s.pbp, &opts()).unwrap();
    let archive = a.manifest.archive.as_ref().unwrap();
    assert_eq!(archive.members.len(), 3);
    assert!(archive.members[0].available);
    assert!(!archive.members[2].available);
    assert!(!a.manifest.disc.complete);
}

#[test]
fn cue_identifies() {
    let s = build(SynthOptions::default());
    let a = Analysis::build(&s.cue, &opts()).unwrap();
    let m = &a.manifest;
    assert_eq!(m.source.kind, "bin_cue");
    assert_eq!(m.source.data_file.as_deref(), Some("test.bin"));
    assert_eq!(m.disc.sector_size, 2352);
    assert!(m.disc.complete);
    let cue = m.cue.as_ref().unwrap();
    assert_eq!(cue.tracks, 1);
    assert_eq!(cue.data_track, 1);
    assert_eq!(cue.data_mode, "MODE2/2352");
    assert_eq!(cue.sector_size, 2352);
}

#[test]
fn extract_files_and_archive() {
    let s = build(SynthOptions::default());
    let mut a = Analysis::build(&s.cue, &opts()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let report = extract(
        &mut a,
        out.path(),
        &ExtractOptions {
            files: true,
            archive: true,
            bin: false,
            partial: false,
        },
    )
    .unwrap();

    assert!(out.path().join("SYSTEM.CNF").exists());
    assert!(out.path().join("SLES_999.99").exists());
    assert!(out.path().join("TEST.GAM").exists());
    assert!(out.path().join("POTTER.DIR").exists());
    assert!(out.path().join("POTTER.DAT").exists());
    assert!(out.path().join("MOVIES/TEST.STR").exists());

    let american = fs::read(out.path().join("archive/AMERICAN.BIN")).unwrap();
    assert_eq!(american.len(), 100);
    assert!(american.iter().all(|&b| b == 0xAA));

    let wad = fs::read(out.path().join("archive/T1L1M000.WAD")).unwrap();
    assert_eq!(wad.len(), 2048);
    assert!(wad.iter().all(|&b| b == 0xBB));

    assert!(report.written.iter().any(|p| p == "POTTER.DAT"));
    assert!(report.written.iter().any(|p| p == "archive/AMERICAN.BIN"));
    assert!(report.skipped.is_empty());
}

#[test]
fn extract_bin_matches_source() {
    let s = build(SynthOptions::default());
    let mut a = Analysis::build(&s.pbp, &opts()).unwrap();
    let out = tempfile::tempdir().unwrap();
    extract(
        &mut a,
        out.path(),
        &ExtractOptions {
            files: false,
            archive: false,
            bin: true,
            partial: false,
        },
    )
    .unwrap();
    let got = fs::read(out.path().join("disc.bin")).unwrap();
    let expected = fs::read(&s.bin).unwrap();
    assert_eq!(got.len(), expected.len());
    assert_eq!(got, expected);
}

#[test]
fn extract_partial_skips_missing_member() {
    let s = build(SynthOptions {
        dat_size: 100_000,
        extra_member: Some((80_000, 2_000)),
        ..Default::default()
    });
    let mut a = Analysis::build(&s.pbp, &opts()).unwrap();

    let out = tempfile::tempdir().unwrap();
    let err = extract(
        &mut a,
        out.path(),
        &ExtractOptions {
            files: false,
            archive: true,
            bin: false,
            partial: false,
        },
    );
    assert!(err.is_err());

    let out = tempfile::tempdir().unwrap();
    let report = extract(
        &mut a,
        out.path(),
        &ExtractOptions {
            files: false,
            archive: true,
            bin: false,
            partial: true,
        },
    )
    .unwrap();
    assert!(report.skipped.iter().any(|x| x.contains("EXTRA.BIN")));
    assert!(out.path().join("archive/AMERICAN.BIN").exists());
    assert!(!out.path().join("archive/EXTRA.BIN").exists());
}

#[test]
fn hash_members_matches_expected() {
    let s = build(SynthOptions::default());
    let a = Analysis::build(
        &s.pbp,
        &AnalyzeOptions {
            hash_source: false,
            hash_large: false,
            hash_members: true,
        },
    )
    .unwrap();
    let archive = a.manifest.archive.as_ref().unwrap();
    assert_eq!(
        archive.members[0].sha256.as_deref(),
        Some(sha256_bytes(&[0xAA; 100]).as_str())
    );
}

#[test]
fn manifest_snapshot() {
    let s = build(SynthOptions::default());
    let a = Analysis::build(&s.cue, &opts()).unwrap();
    let mut m = a.manifest.clone();
    if m.source.sha256.is_some() {
        m.source.sha256 = Some("[sha256]".into());
    }
    for f in &mut m.disc.files {
        if f.sha256.is_some() {
            f.sha256 = Some("[sha256]".into());
        }
    }
    insta::assert_json_snapshot!(m);
}

#[test]
fn truncated_pbp_is_rejected() {
    let s = build(SynthOptions::default());
    let data = fs::read(&s.pbp).unwrap();
    let cut = &data[..0x1000];
    let path = s.dir.path().join("trunc.pbp");
    fs::write(&path, cut).unwrap();
    let err = Analysis::build(&path, &opts());
    assert!(err.is_err());
}

#[test]
fn cue_without_bin_is_rejected() {
    let s = build(SynthOptions::default());
    fs::remove_file(&s.bin).unwrap();
    let err = Analysis::build(&s.cue, &opts());
    assert!(err.is_err());
}

#[test]
fn cli_identify_verify_extract() {
    let s = build(SynthOptions::default());
    let bin = env!("CARGO_BIN_EXE_hp1-disc");

    let out = Command::new(bin)
        .args(["identify", s.pbp.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["identification"]["serial"], "SLES-99999");
    assert_eq!(v["disc"]["complete"], true);

    let verify = Command::new(bin)
        .args(["verify", s.pbp.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        verify.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&verify.stderr)
    );

    let dest = tempfile::tempdir().unwrap();
    let ext = Command::new(bin)
        .args([
            "extract",
            s.pbp.to_str().unwrap(),
            "--out",
            dest.path().to_str().unwrap(),
            "--what",
            "all",
            "--no-hash",
        ])
        .output()
        .unwrap();
    assert!(
        ext.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&ext.stderr)
    );
    assert!(dest.path().join("SYSTEM.CNF").exists());
    assert!(dest.path().join("archive/AMERICAN.BIN").exists());
    assert!(dest.path().join("manifest.json").exists());
}

#[test]
fn cli_verify_incomplete_exits_2() {
    let s = build(SynthOptions {
        volume_space: 128,
        ..Default::default()
    });
    let bin = env!("CARGO_BIN_EXE_hp1-disc");
    let out = Command::new(bin)
        .args(["verify", s.pbp.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn dir_rejects_traversal() {
    let mut d = Vec::new();
    d.extend_from_slice(&1u32.to_le_bytes());
    let mut name = [0u8; 12];
    name[..2].copy_from_slice(b"..");
    d.extend_from_slice(&name);
    d.extend_from_slice(&1u32.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    assert!(PotterDir::parse(&d).is_err());
}

proptest! {
    #[test]
    fn dir_parse_never_panics(data in prop::collection::vec(any::<u8>(), 0..4096)) {
        let _ = PotterDir::parse(&data);
    }

    #[test]
    fn sfo_parse_never_panics(data in prop::collection::vec(any::<u8>(), 0..4096)) {
        let _ = Sfo::parse(&data);
    }
}
