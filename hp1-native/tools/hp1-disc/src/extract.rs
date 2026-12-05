//! Extracción segura a disco.

use crate::analyze::Analysis;
use crate::dat_dir::{member_available, DirEntry};
use crate::error::{Error, Result};
use crate::iso9660::IsoFile;
use crate::sector::SectorSource;
use crate::util::sanitize_name;
use std::fs::{create_dir_all, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

pub struct ExtractReport {
    pub written: Vec<String>,
    pub skipped: Vec<String>,
    pub bytes: u64,
}

impl ExtractReport {
    fn new() -> Self {
        Self {
            written: Vec::new(),
            skipped: Vec::new(),
            bytes: 0,
        }
    }
}

pub struct ExtractOptions {
    pub files: bool,
    pub archive: bool,
    pub bin: bool,
    pub partial: bool,
}

pub fn extract(
    analysis: &mut Analysis,
    out: &Path,
    opts: &ExtractOptions,
) -> Result<ExtractReport> {
    create_dir_all(out).map_err(|e| Error::io_path(out, e))?;
    let mut report = ExtractReport::new();

    if opts.files {
        let files = analysis.iso.files.clone();
        for f in &files {
            if f.is_dir {
                continue;
            }
            if !analysis.iso.available(f) {
                let msg = format!("{}: fuera de los sectores presentes", f.path);
                if !opts.partial {
                    return Err(Error::truncated(format!(
                        "{msg} (usa --partial para omitir)"
                    )));
                }
                report.skipped.push(msg);
                continue;
            }
            tracing::debug!(file = %f.path, "extrayendo archivo ISO");
            let dest = safe_output_path(out, &f.path)?;
            if let Some(parent) = dest.parent() {
                create_dir_all(parent).map_err(|e| Error::io_path(parent, e))?;
            }
            let n = copy_iso_file(analysis.opened.source(), f, &dest)?;
            report.bytes += n;
            report.written.push(f.path.clone());
        }
    }

    if opts.bin {
        let dest = out.join("disc.bin");
        let n = write_raw_image(analysis.opened.source(), &dest)?;
        report.bytes += n;
        report.written.push("disc.bin".to_string());
    }

    if opts.archive {
        let dat_lba = analysis
            .dat_lba
            .ok_or_else(|| Error::format("no hay POTTER.DAT para extraer el archivo"))?;
        let entries: Vec<DirEntry> = analysis
            .dir
            .as_ref()
            .ok_or_else(|| Error::format("no hay POTTER.DIR válido"))?
            .entries
            .clone();
        let dat_available = analysis
            .manifest
            .archive
            .as_ref()
            .map(|a| a.dat_available)
            .unwrap_or(0);
        let archive_dir = out.join("archive");
        create_dir_all(&archive_dir).map_err(|e| Error::io_path(&archive_dir, e))?;

        for e in &entries {
            if !member_available(e, dat_available) {
                let msg = format!("{}: no cabe en los bytes disponibles del DAT", e.name);
                if !opts.partial {
                    return Err(Error::truncated(format!(
                        "{msg} (usa --partial para omitir)"
                    )));
                }
                report.skipped.push(msg);
                continue;
            }
            tracing::debug!(member = %e.name, "extrayendo miembro del DAT");
            let dest = archive_dir.join(sanitize_name(&e.name)?);
            let n = copy_dat_member(analysis.opened.source(), dat_lba, e, &dest)?;
            report.bytes += n;
            report.written.push(format!("archive/{}", e.name));
        }
    }

    Ok(report)
}

fn safe_output_path(out: &Path, rel: &str) -> Result<PathBuf> {
    let mut path = out.to_path_buf();
    for comp in rel.split('/') {
        path.push(sanitize_name(comp)?);
    }
    Ok(path)
}

fn copy_iso_file(src: &mut dyn SectorSource, file: &IsoFile, dest: &Path) -> Result<u64> {
    let f = File::create(dest).map_err(|e| Error::io_path(dest, e))?;
    let mut w = BufWriter::new(f);
    let mut remaining = file.size as u64;
    let mut lba = file.lba;
    let mut written = 0u64;
    while remaining > 0 {
        let sec = src.read_user_sector(lba)?;
        let n = remaining.min(2048) as usize;
        w.write_all(&sec[..n])?;
        remaining -= n as u64;
        written += n as u64;
        lba += 1;
    }
    w.flush()?;
    Ok(written)
}

fn copy_dat_member(
    src: &mut dyn SectorSource,
    dat_lba: u32,
    entry: &DirEntry,
    dest: &Path,
) -> Result<u64> {
    let abs = dat_lba as u64 * 2048 + entry.offset as u64;
    let mut lba = (abs / 2048) as u32;
    let mut skip = (abs % 2048) as usize;
    let mut remaining = entry.size as u64;
    let f = File::create(dest).map_err(|e| Error::io_path(dest, e))?;
    let mut w = BufWriter::new(f);
    let mut written = 0u64;
    while remaining > 0 {
        let sec = src.read_user_sector(lba)?;
        let avail = 2048 - skip;
        let n = remaining.min(avail as u64) as usize;
        w.write_all(&sec[skip..skip + n])?;
        remaining -= n as u64;
        written += n as u64;
        skip = 0;
        lba += 1;
    }
    w.flush()?;
    Ok(written)
}

fn write_raw_image(src: &mut dyn SectorSource, dest: &Path) -> Result<u64> {
    let f = File::create(dest).map_err(|e| Error::io_path(dest, e))?;
    let mut w = BufWriter::new(f);
    let mut written = 0u64;
    for lba in 0..src.sector_count() {
        let raw = src.read_raw_sector(lba)?;
        w.write_all(&raw)?;
        written += raw.len() as u64;
    }
    w.flush()?;
    Ok(written)
}
