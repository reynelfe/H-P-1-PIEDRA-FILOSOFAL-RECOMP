//! Constructor de discos sintéticos para pruebas.
//!
//! No contiene datos del juego: todo son patrones generados (0xAA, 0xBB) y
//! nombres ficticios. Se usa para probar PBP, BIN/CUE, ISO9660 y DAT/DIR sin
//! depender de una copia real.

#![allow(dead_code)]

use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SECTOR: usize = 2352;
pub const USER: usize = 2048;
pub const SECTORS: usize = 64;

#[derive(Clone, Debug)]
pub struct SynthOptions {
    /// Sectores declarados por el PVD. Si es mayor que SECTORS, la imagen
    /// se considera incompleta.
    pub volume_space: u32,
    /// Tamaño declarado de POTTER.DAT en el ISO.
    pub dat_size: u32,
    /// Offset/tamaño del tercer miembro (para probar disponibilidad).
    pub extra_member: Option<(u32, u32)>,
    pub title: String,
}

impl Default for SynthOptions {
    fn default() -> Self {
        Self {
            volume_space: SECTORS as u32,
            dat_size: 4096,
            extra_member: None,
            title: "Synthetic Test Disc".to_string(),
        }
    }
}

pub struct Synth {
    pub dir: tempfile::TempDir,
    pub bin: PathBuf,
    pub cue: PathBuf,
    pub pbp: PathBuf,
    pub opts: SynthOptions,
}

pub fn build(opts: SynthOptions) -> Synth {
    let dir = tempfile::tempdir().expect("tempdir");
    let bin_path = dir.path().join("test.bin");
    let cue_path = dir.path().join("test.cue");
    let pbp_path = dir.path().join("test.pbp");

    let bin = build_bin(&opts);
    fs::write(&bin_path, &bin).unwrap();
    fs::write(
        &cue_path,
        "FILE \"test.bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n",
    )
    .unwrap();
    fs::write(&pbp_path, build_pbp(&bin, &opts)).unwrap();

    Synth {
        dir,
        bin: bin_path,
        cue: cue_path,
        pbp: pbp_path,
        opts,
    }
}

fn msf(lba: u32) -> (u8, u8, u8) {
    let lba = lba + 150;
    (
        (lba / 4500) as u8,
        ((lba / 75) % 60) as u8,
        (lba % 75) as u8,
    )
}

fn put_user(bin: &mut [u8], lba: u32, data: &[u8]) {
    let mut off = 0;
    let mut current = lba as usize;
    while off < data.len() {
        let n = (data.len() - off).min(USER);
        let dst = current * SECTOR + 24;
        bin[dst..dst + n].copy_from_slice(&data[off..off + n]);
        off += n;
        current += 1;
    }
}

fn dir_record(lba: u32, size: u32, flags: u8, name: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; 33 + name.len()];
    r[2..6].copy_from_slice(&lba.to_le_bytes());
    r[6..10].copy_from_slice(&lba.to_be_bytes());
    r[10..14].copy_from_slice(&size.to_le_bytes());
    r[14..18].copy_from_slice(&size.to_be_bytes());
    // fecha: 7 bytes a cero
    r[25] = flags;
    r[28..30].copy_from_slice(&1u16.to_le_bytes());
    r[30..32].copy_from_slice(&1u16.to_be_bytes());
    r[32] = name.len() as u8;
    r[33..].copy_from_slice(name);
    if r.len() % 2 == 1 {
        r.push(0);
    }
    r[0] = r.len() as u8;
    r
}

fn pack_dir(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(USER);
    for rec in records {
        if out.len() + rec.len() > USER {
            while out.len() % USER != 0 {
                out.push(0);
            }
        }
        out.extend_from_slice(rec);
    }
    while out.len() < USER {
        out.push(0);
    }
    out
}

fn pvd(volume_space: u32, root: &[u8]) -> Vec<u8> {
    let mut p = vec![0u8; USER];
    p[0] = 1;
    p[1..6].copy_from_slice(b"CD001");
    p[6] = 1;
    p[8..8 + 11].copy_from_slice(b"PLAYSTATION");
    p[40..40 + 9].copy_from_slice(b"TEST_DISC");
    p[80..84].copy_from_slice(&volume_space.to_le_bytes());
    p[84..88].copy_from_slice(&volume_space.to_be_bytes());
    p[128..130].copy_from_slice(&(USER as u16).to_le_bytes());
    p[130..132].copy_from_slice(&(USER as u16).to_be_bytes());
    p[156..156 + root.len()].copy_from_slice(root);
    p
}

fn build_bin(opts: &SynthOptions) -> Vec<u8> {
    let mut bin = vec![0u8; SECTORS * SECTOR];
    for lba in 0..SECTORS {
        let off = lba * SECTOR;
        bin[off] = 0x00;
        for b in &mut bin[off + 1..off + 11] {
            *b = 0xFF;
        }
        bin[off + 11] = 0x00;
        let (mm, ss, ff) = msf(lba as u32);
        bin[off + 12] = mm;
        bin[off + 13] = ss;
        bin[off + 14] = ff;
        bin[off + 15] = 2;
    }

    let root_rec = dir_record(18, USER as u32, 0x02, &[0]);
    put_user(&mut bin, 16, &pvd(opts.volume_space, &root_rec));

    let cnf = b"BOOT=cdrom:\\SLES_999.99;1\r\nTCB=4\r\nEVENT=10\r\nSTACK=801fff00\r\n\r\n";
    let cnf_len = cnf.len() as u32;

    let mut exe = vec![0u8; 2048];
    exe[..8].copy_from_slice(b"PS-X EXE");
    exe[0x10..0x14].copy_from_slice(&0x103ddcu32.to_le_bytes());
    exe[0x18..0x1c].copy_from_slice(&0x100000u32.to_le_bytes());
    exe[0x1c..0x20].copy_from_slice(&0xd800u32.to_le_bytes());

    let mut dir = Vec::new();
    let n = if opts.extra_member.is_some() { 3 } else { 2 };
    dir.extend_from_slice(&(n as u32).to_le_bytes());
    let entries: Vec<(&str, u32, u32)> = match opts.extra_member {
        Some((off, size)) => vec![
            ("AMERICAN.BIN", 100, 0),
            ("T1L1M000.WAD", 2048, 2048),
            ("EXTRA.BIN", size, off),
        ],
        None => vec![("AMERICAN.BIN", 100, 0), ("T1L1M000.WAD", 2048, 2048)],
    };
    for (name, size, off) in entries {
        let mut nm = [0u8; 12];
        nm[..name.len()].copy_from_slice(name.as_bytes());
        dir.extend_from_slice(&nm);
        dir.extend_from_slice(&size.to_le_bytes());
        dir.extend_from_slice(&off.to_le_bytes());
    }

    let mut root_records = vec![
        dir_record(18, USER as u32, 0x02, &[0]),
        dir_record(18, USER as u32, 0x02, &[1]),
    ];
    root_records.push(dir_record(20, cnf_len, 0, b"SYSTEM.CNF;1"));
    root_records.push(dir_record(21, 2048, 0, b"SLES_999.99;1"));
    root_records.push(dir_record(22, dir.len() as u32, 0, b"POTTER.DIR;1"));
    root_records.push(dir_record(24, opts.dat_size, 0, b"POTTER.DAT;1"));
    root_records.push(dir_record(30, USER as u32, 0x02, b"MOVIES"));
    root_records.push(dir_record(32, 2048, 0, b"TEST.GAM;1"));
    put_user(&mut bin, 18, &pack_dir(&root_records));

    put_user(&mut bin, 20, cnf);
    put_user(&mut bin, 21, &exe);
    put_user(&mut bin, 22, &dir);

    let mut gam = vec![0u8; 2048];
    gam[..8].copy_from_slice(b"PS-X EXE");
    gam[0x10..0x14].copy_from_slice(&0x5b2c8u32.to_le_bytes());
    gam[0x18..0x1c].copy_from_slice(&0x10000u32.to_le_bytes());
    gam[0x1c..0x20].copy_from_slice(&0x69000u32.to_le_bytes());
    put_user(&mut bin, 32, &gam);

    let mut dat = vec![0u8; 4096];
    dat[..100].fill(0xAA);
    dat[2048..].fill(0xBB);
    put_user(&mut bin, 24, &dat);

    let movie_records = vec![
        dir_record(30, USER as u32, 0x02, &[0]),
        dir_record(30, USER as u32, 0x02, &[1]),
        dir_record(31, 2048, 0, b"TEST.STR;1"),
    ];
    put_user(&mut bin, 30, &pack_dir(&movie_records));

    let mut movie = vec![0u8; 2048];
    movie[..8].copy_from_slice(b"RIFFTEST");
    put_user(&mut bin, 31, &movie);

    bin
}

fn build_sfo(entries: &[(&str, &str)]) -> Vec<u8> {
    let count = entries.len();
    let key_start = 20 + 16 * count;
    let mut keys = Vec::new();
    let mut vals = Vec::new();
    let mut index = Vec::new();
    for (k, v) in entries {
        let key_off = keys.len();
        keys.extend_from_slice(k.as_bytes());
        keys.push(0);
        let data_off = vals.len();
        vals.extend_from_slice(v.as_bytes());
        vals.push(0);
        index.extend_from_slice(&(key_off as u16).to_le_bytes());
        index.extend_from_slice(&0x0204u16.to_le_bytes());
        index.extend_from_slice(&(v.len() as u32 + 1).to_le_bytes());
        index.extend_from_slice(&(v.len() as u32 + 1).to_le_bytes());
        index.extend_from_slice(&(data_off as u32).to_le_bytes());
    }
    while (key_start + keys.len()) % 4 != 0 {
        keys.push(0);
    }
    let data_start = key_start + keys.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"\0PSF");
    out.extend_from_slice(&0x101u32.to_le_bytes());
    out.extend_from_slice(&(key_start as u32).to_le_bytes());
    out.extend_from_slice(&(data_start as u32).to_le_bytes());
    out.extend_from_slice(&(count as u32).to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&keys);
    out.extend_from_slice(&vals);
    out
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

fn build_pbp(bin: &[u8], opts: &SynthOptions) -> Vec<u8> {
    let sfo = build_sfo(&[
        ("DISC_ID", "SLES99999"),
        ("TITLE", opts.title.as_str()),
        ("CATEGORY", "ME"),
        ("REGION", "32768"),
    ]);
    let sfo_off = 0x28usize;
    let icon_off = (sfo_off + sfo.len() + 3) & !3;
    let data_psx_off = (icon_off + 16 + 3) & !3;

    let mut psx = vec![0u8; 0x100000];
    psx[..12].copy_from_slice(b"PSISOIMG0000");
    psx[0x400..0x410].copy_from_slice(b"_SLES_99999\0\0\0\0\0");
    let title = opts.title.as_bytes();
    psx[0x122C..0x122C + title.len().min(200)].copy_from_slice(&title[..title.len().min(200)]);

    let mut compressed_total = 0u32;
    let mut blocks = Vec::new();
    for (i, chunk) in bin.chunks(0x10 * SECTOR).enumerate() {
        let comp = deflate(chunk);
        let off = 0x4000 + i * 0x20;
        psx[off..off + 4].copy_from_slice(&compressed_total.to_le_bytes());
        psx[off + 4..off + 6].copy_from_slice(&(comp.len() as u16).to_le_bytes());
        psx[off + 6..off + 8].copy_from_slice(&0u16.to_le_bytes());
        // sha1_prefix = 0 (sin verificación)
        compressed_total += comp.len() as u32;
        blocks.push(comp);
    }
    let section_size = 0x100000 + compressed_total;
    psx[0x0C..0x10].copy_from_slice(&section_size.to_le_bytes());
    for comp in blocks {
        psx.extend_from_slice(&comp);
    }

    // STARTDAT completo
    let mut sd = vec![0u8; 0x50];
    sd[..8].copy_from_slice(b"STARTDAT");
    sd[8..12].copy_from_slice(&1u32.to_le_bytes());
    sd[12..16].copy_from_slice(&1u32.to_le_bytes());
    sd[16..20].copy_from_slice(&0x50u32.to_le_bytes());
    sd[20..24].copy_from_slice(&0x10u32.to_le_bytes());
    sd.extend_from_slice(&[0x5A; 0x10]);

    let mut out = vec![0u8; data_psx_off];
    out[..4].copy_from_slice(b"\0PBP");
    out[4..8].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    let offsets = [
        sfo_off as u32,
        icon_off as u32,
        icon_off as u32,
        icon_off as u32,
        icon_off as u32,
        icon_off as u32,
        icon_off as u32,
        data_psx_off as u32,
    ];
    for (i, off) in offsets.iter().enumerate() {
        out[8 + i * 4..12 + i * 4].copy_from_slice(&off.to_le_bytes());
    }
    out[sfo_off..sfo_off + sfo.len()].copy_from_slice(&sfo);
    out[icon_off..icon_off + 8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    out.extend_from_slice(&psx);
    out.extend_from_slice(&sd);
    out
}

pub fn read_file(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap()
}
