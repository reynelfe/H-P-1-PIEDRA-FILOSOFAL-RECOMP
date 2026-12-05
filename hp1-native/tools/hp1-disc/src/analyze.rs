//! Orquestación: abrir la fuente, identificar la versión, recorrer el ISO,
//! parsear el archivo y construir el manifiesto.

use crate::cue::CueSheet;
use crate::dat_dir::{member_available, DirEntry, DirValidation, PotterDir};
use crate::error::{Error, Result};
use crate::iso9660::{read_bytes, DirRecord, Iso, IsoFile};
use crate::manifest::{
    ArchiveInfo, CueInfo, DiscInfo, FileInfo, Identification, Manifest, MemberInfo, PbpInfo,
    PsxExeInfo, SourceInfo,
};
use crate::pbp::{blocks_fingerprint, Pbp, PbpSource};
use crate::sector::{BinSource, SectorSource};
use crate::util::{sha256_file, u32_le};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const MAX_SMALL_HASH: u32 = 1 << 20;
const MAX_MEMBER_HASH: u32 = 64 << 20;
const MAX_SYSTEM_CNF: u32 = 4096;

#[derive(Debug, Clone)]
pub struct AnalyzeOptions {
    pub hash_source: bool,
    pub hash_large: bool,
    pub hash_members: bool,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self {
            hash_source: true,
            hash_large: false,
            hash_members: false,
        }
    }
}

enum Inner {
    Pbp(PbpSource),
    Bin(BinSource),
}

pub struct OpenedSource {
    pub kind: &'static str,
    pub input_name: String,
    pub data_file: Option<String>,
    pub data_path: PathBuf,
    pub bytes: u64,
    pub pbp_meta: Option<Pbp>,
    pub cue_meta: Option<CueSheet>,
    inner: Inner,
}

impl OpenedSource {
    pub fn open(path: &Path) -> Result<Self> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let input_name = file_name(path);
        if !path.exists() {
            return Err(Error::io_path(
                path,
                std::io::Error::from(std::io::ErrorKind::NotFound),
            ));
        }

        if ext == "cue" {
            let cue = CueSheet::parse(path)?;
            let bin = cue.data_file()?;
            let bytes = std::fs::metadata(&bin)
                .map_err(|e| Error::io_path(&bin, e))?
                .len();
            let src = BinSource::open(&bin, Some(cue.data_track.sector_size))?;
            return Ok(Self {
                kind: "bin_cue",
                input_name,
                data_file: Some(file_name(&bin)),
                data_path: bin,
                bytes,
                pbp_meta: None,
                cue_meta: Some(cue),
                inner: Inner::Bin(src),
            });
        }

        if ext == "pbp" || crate::pbp::looks_like_pbp(path)? {
            let (pbp, src) = PbpSource::open(path)?;
            let bytes = pbp.file_size;
            return Ok(Self {
                kind: "pbp",
                input_name,
                data_file: None,
                data_path: path.to_path_buf(),
                bytes,
                pbp_meta: Some(pbp),
                cue_meta: None,
                inner: Inner::Pbp(src),
            });
        }

        if ext == "bin" || ext == "iso" {
            let src = BinSource::open(path, None)?;
            let kind = if src.sector_size() == 2048 {
                "iso"
            } else {
                "bin"
            };
            let bytes = std::fs::metadata(path)
                .map_err(|e| Error::io_path(path, e))?
                .len();
            return Ok(Self {
                kind,
                input_name,
                data_file: None,
                data_path: path.to_path_buf(),
                bytes,
                pbp_meta: None,
                cue_meta: None,
                inner: Inner::Bin(src),
            });
        }

        Err(Error::unsupported(format!(
            "{}: extensión no reconocida (usa PBP, CUE, BIN o ISO)",
            path.display()
        )))
    }

    pub fn source(&mut self) -> &mut dyn SectorSource {
        match &mut self.inner {
            Inner::Pbp(s) => s,
            Inner::Bin(s) => s,
        }
    }
}

pub struct Analysis {
    pub opened: OpenedSource,
    pub iso: Iso,
    pub manifest: Manifest,
    pub dir: Option<PotterDir>,
    pub validation: Option<DirValidation>,
    pub dat_lba: Option<u32>,
    pub boot_name: String,
    pub main_name: Option<String>,
}

impl Analysis {
    pub fn build(path: &Path, opts: &AnalyzeOptions) -> Result<Self> {
        tracing::debug!(source = %path.display(), "abriendo fuente");
        let mut opened = OpenedSource::open(path)?;

        let iso = {
            let src = opened.source();
            Iso::read(src)?
        };

        let mut warnings: Vec<String> = Vec::new();
        let mut errors: Vec<String> = Vec::new();

        // SYSTEM.CNF y ejecutable de arranque.
        let system_cnf = iso.find("SYSTEM.CNF");
        let boot_from_cnf = if let Some(f) = system_cnf {
            if f.size <= MAX_SYSTEM_CNF {
                let src = opened.source();
                let bytes = read_bytes(src, f.lba, f.size, MAX_SYSTEM_CNF)?;
                parse_boot(&bytes)
            } else {
                None
            }
        } else {
            None
        };

        let boot_name = boot_from_cnf
            .clone()
            .or_else(|| {
                iso.files
                    .iter()
                    .find(|f| !f.is_dir && serial_from_exec(&f.path).is_some())
                    .map(|f| f.path.clone())
            })
            .ok_or_else(|| Error::format("no se encontró un ejecutable PS-X EXE de arranque"))?;
        let boot_file = iso.find(&boot_name);
        if boot_from_cnf.is_none() {
            warnings.push(
                "SYSTEM.CNF ausente o sin BOOT=; el ejecutable se infirió del nombre".to_string(),
            );
        }

        let mut gams: Vec<&IsoFile> = iso
            .files
            .iter()
            .filter(|f| !f.is_dir && f.path.to_ascii_uppercase().ends_with(".GAM"))
            .collect();
        gams.sort_by_key(|f| std::cmp::Reverse(f.size));
        if gams.len() > 1 {
            warnings.push(format!(
                "varios ejecutables .GAM: {}; se usa {}",
                gams.iter()
                    .map(|f| f.path.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                gams[0].path
            ));
        }
        let main = gams.first().copied();
        let main_name = main.map(|f| f.path.clone());
        if main.is_none() {
            warnings.push("no se encontró un ejecutable principal .GAM".to_string());
        }

        let serial = serial_from_exec(&boot_name).unwrap_or_else(|| "UNKNOWN".to_string());
        let region = region_of(&serial).to_string();
        tracing::info!(serial = %serial, region = %region, "copia identificada");

        // PS-X EXE.
        let boot_exe = match boot_file {
            Some(f) => read_psx_exe(&mut *opened.source(), f)?,
            None => None,
        };
        let main_exe = match main {
            Some(f) => read_psx_exe(&mut *opened.source(), f)?,
            None => None,
        };

        // Archivo POTTER.
        let dir_file = iso.find("POTTER.DIR");
        let dat_file = iso.find("POTTER.DAT");
        let dat_size = dat_file.map(|f| f.size).unwrap_or(0);
        let dat_lba = dat_file.map(|f| f.lba);
        let observed_bytes = iso.observed_sectors as u64 * 2048;
        let dat_available = match dat_file {
            Some(dat) => {
                let start = dat.lba as u64 * 2048;
                (dat.size as u64).min(observed_bytes.saturating_sub(start))
            }
            None => 0,
        };

        let mut dir = None;
        let mut validation = None;
        if let Some(df) = dir_file {
            let src = opened.source();
            let bytes = read_bytes(src, df.lba, df.size, 4 << 20)?;
            match PotterDir::parse(&bytes) {
                Ok(d) => {
                    let v = d.validate(dat_size);
                    dir = Some(d);
                    validation = Some(v);
                }
                Err(e) => {
                    errors.push(format!("POTTER.DIR inválido: {e}"));
                }
            }
        } else {
            warnings.push("POTTER.DIR no encontrado".to_string());
        }
        if dat_file.is_none() {
            warnings.push("POTTER.DAT no encontrado".to_string());
        }

        if let Some(v) = &validation {
            if !v.out_of_range.is_empty() {
                warnings.push(format!(
                    "{} miembros del DIR exceden el tamaño del DAT",
                    v.out_of_range.len()
                ));
            }
            if !v.overlaps.is_empty() {
                warnings.push(format!("{} solapamientos en POTTER.DIR", v.overlaps.len()));
            }
            if !v.duplicates.is_empty() {
                warnings.push(format!(
                    "{} nombres duplicados en POTTER.DIR",
                    v.duplicates.len()
                ));
            }
        }

        let missing_sectors = iso
            .volume
            .volume_space_size
            .saturating_sub(iso.observed_sectors);
        if missing_sectors > 0 {
            warnings.push(format!(
                "ISO incompleta: {} de {} sectores presentes (faltan {})",
                iso.observed_sectors, iso.volume.volume_space_size, missing_sectors
            ));
        }

        let dir_ok = validation
            .as_ref()
            .map(|v| v.out_of_range.is_empty())
            .unwrap_or(true);
        let dat_ok = match (&validation, dat_file) {
            (Some(v), Some(_)) => v.max_end <= dat_available,
            _ => true,
        };
        let complete = missing_sectors == 0 && dir_ok && dat_ok;

        // Archivos del ISO (con hashes pequeños).
        let mut files = Vec::with_capacity(iso.files.len());
        for f in &iso.files {
            let available = iso.available(f);
            let is_boot = f.path == boot_name;
            let is_main = main.map(|m| m.path == f.path).unwrap_or(false);
            let psx_exe = if is_boot {
                boot_exe.clone()
            } else if is_main {
                main_exe.clone()
            } else {
                None
            };
            let mut sha256 = None;
            if !f.is_dir && available && (f.size <= MAX_SMALL_HASH || opts.hash_large) {
                let src = opened.source();
                sha256 = Some(hash_iso_file(src, f)?);
            }
            files.push(FileInfo {
                path: f.path.clone(),
                lba: f.lba,
                size: f.size,
                is_dir: f.is_dir,
                available,
                sha256,
                psx_exe,
            });
        }

        // Miembros del archivo.
        let archive = match (&dir, dat_file) {
            (Some(d), Some(dat)) => {
                let mut members = Vec::with_capacity(d.entries.len());
                for e in &d.entries {
                    let available = member_available(e, dat_available);
                    let sha256 = if opts.hash_members && available && e.size <= MAX_MEMBER_HASH {
                        let src = opened.source();
                        Some(hash_dat_member(src, dat.lba, e)?)
                    } else {
                        None
                    };
                    members.push(MemberInfo {
                        name: e.name.clone(),
                        offset: e.offset,
                        size: e.size,
                        available,
                        sha256,
                    });
                }
                Some(ArchiveInfo {
                    dir_file: "POTTER.DIR".to_string(),
                    dat_file: dat.path.clone(),
                    entry_count: d.entry_count(),
                    dat_size: dat.size,
                    dat_available,
                    members,
                })
            }
            _ => None,
        };

        let title = known_title(&serial).map(|s| s.to_string()).or_else(|| {
            opened
                .pbp_meta
                .as_ref()
                .and_then(|p| p.psx.as_ref()?.title.clone())
        });

        let compatibility = if known_title(&serial).is_some() {
            "known"
        } else {
            "unverified"
        };
        if compatibility == "unverified" {
            warnings.push(format!(
                "serial {serial} no catalogado; compatibilidad sin verificar"
            ));
        }

        if let Some(pbp) = &opened.pbp_meta {
            if let Some(psx) = &pbp.psx {
                if psx.blocks.iter().all(|b| b.sha1_prefix == [0u8; 16]) {
                    warnings.push(
                        "PSISOIMG sin checksums SHA-1 de bloque; no se verifica integridad"
                            .to_string(),
                    );
                }
                if let Some(sd) = &psx.start_dat {
                    if !sd.complete() {
                        warnings.push(format!(
                            "STARTDAT truncado: {} de {} bytes",
                            sd.available,
                            sd.expected_size()
                        ));
                    }
                }
            }
        }

        let source_sha256 = if opts.hash_source {
            Some(sha256_file(&opened.data_path)?)
        } else {
            None
        };

        let sector_size = opened.source().sector_size();
        let source = SourceInfo {
            kind: opened.kind.to_string(),
            file_name: opened.input_name.clone(),
            data_file: opened.data_file.clone(),
            bytes: opened.bytes,
            sha256: source_sha256,
        };
        let identification = Identification {
            platform: "ps1".to_string(),
            edition: edition_of(opened.kind).to_string(),
            region,
            serial,
            title,
            executable: boot_name.clone(),
            main_executable: main_name.clone(),
            boot_file: if system_cnf.is_some() {
                "SYSTEM.CNF".to_string()
            } else {
                "unknown".to_string()
            },
            compatibility: compatibility.to_string(),
        };
        let disc = DiscInfo {
            volume_id: iso.volume.volume_id.clone(),
            system_id: iso.volume.system_id.clone(),
            sector_size,
            volume_space_sectors: iso.volume.volume_space_size,
            observed_sectors: iso.observed_sectors,
            complete,
            missing_sectors,
            files,
        };

        let mut manifest = Manifest::new(source, identification, disc, archive);
        manifest.warnings = warnings;
        manifest.errors = errors;

        if let Some(pbp) = &opened.pbp_meta {
            if let Some(psx) = &pbp.psx {
                manifest.pbp = Some(PbpInfo {
                    version: pbp.version,
                    section_size: psx.section_size,
                    disc_id: psx.disc_id.clone(),
                    blocks: psx.blocks.len(),
                    observed_sectors: psx.observed_sectors,
                    start_dat_complete: psx.start_dat.as_ref().map(|s| s.complete()),
                    block_table_sha256: blocks_fingerprint(psx),
                });
            }
        }
        if let Some(cue) = &opened.cue_meta {
            manifest.cue = Some(CueInfo {
                tracks: cue.tracks.len(),
                data_track: cue.data_track.number,
                data_mode: cue.data_track.mode.clone(),
                sector_size: cue.data_track.sector_size,
                data_file: Path::new(&cue.data_track.file)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| cue.data_track.file.clone()),
            });
        }
        manifest.validate()?;

        Ok(Self {
            opened,
            iso,
            manifest,
            dir,
            validation,
            dat_lba,
            boot_name,
            main_name,
        })
    }

    pub fn is_complete(&self) -> bool {
        self.manifest.disc.complete
    }

    pub fn print_summary(&self) {
        let m = &self.manifest;
        println!(
            "Fuente:        {} ({}, {})",
            m.source.file_name,
            m.source.kind,
            crate::util::fmt_bytes(m.source.bytes)
        );
        if let Some(sha) = &m.source.sha256 {
            println!("SHA-256:       {sha}");
        }
        println!(
            "Identificación: {} | {} | {}",
            m.identification.serial, m.identification.region, m.identification.edition
        );
        if let Some(t) = &m.identification.title {
            println!("Título:        {t}");
        }
        println!(
            "Ejecutable:    {} (principal: {})",
            m.identification.executable,
            m.identification.main_executable.as_deref().unwrap_or("—")
        );
        println!(
            "Volumen:       {} | {} sectores | {}",
            m.disc.volume_id, m.disc.volume_space_sectors, m.disc.system_id
        );
        println!(
            "Sectores:      observados {} / declarados {} | {}",
            m.disc.observed_sectors,
            m.disc.volume_space_sectors,
            if m.disc.complete {
                "COMPLETO"
            } else {
                "INCOMPLETO"
            }
        );
        if let Some(a) = &m.archive {
            println!(
                "Archivo:       {} entradas | DAT {} | disponible {}",
                a.entry_count,
                crate::util::fmt_bytes(a.dat_size as u64),
                crate::util::fmt_bytes(a.dat_available)
            );
            let missing = a.members.iter().filter(|x| !x.available).count();
            if missing > 0 {
                println!("Miembros:      {missing} no disponibles");
            }
        }
        for w in &m.warnings {
            println!("Aviso:         {w}");
        }
        for e in &m.errors {
            println!("Error:         {e}");
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

fn edition_of(kind: &str) -> &'static str {
    match kind {
        "pbp" => "PSN PS1 Classic (PSP EBOOT)",
        "bin_cue" => "Retail disc image (BIN/CUE)",
        "bin" => "Retail disc image (BIN)",
        "iso" => "ISO image",
        _ => "unknown",
    }
}

fn region_of(serial: &str) -> &'static str {
    if serial.starts_with("SLUS") || serial.starts_with("SCUS") {
        "NTSC-U"
    } else if serial.starts_with("SLES") || serial.starts_with("SCES") {
        "PAL"
    } else if serial.starts_with("SLPS") || serial.starts_with("SCPS") || serial.starts_with("SLPM")
    {
        "NTSC-J"
    } else {
        "unknown"
    }
}

fn known_title(serial: &str) -> Option<&'static str> {
    match serial {
        "SLES-03663" => Some("Harry Potter and the Philosopher's Stone (Europe) (Es,It,Pt)"),
        "SLES-03662" => Some("Harry Potter and the Philosopher's Stone (Europe)"),
        "SLUS-01415" => Some("Harry Potter and the Sorcerer's Stone (USA)"),
        _ => None,
    }
}

pub fn serial_from_exec(name: &str) -> Option<String> {
    let base = name.split(';').next()?.trim();
    let (prefix, rest) = base.split_once('_')?;
    let (num, ver) = rest.split_once('.')?;
    if prefix.len() != 4 || num.len() != 3 || ver.len() != 2 {
        return None;
    }
    if !prefix.chars().all(|c| c.is_ascii_uppercase())
        || !num.chars().all(|c| c.is_ascii_digit())
        || !ver.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some(format!("{prefix}-{num}{ver}"))
}

fn parse_boot(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    for raw in text.lines() {
        let line = raw.trim();
        if line.len() > 5 && line[..5].eq_ignore_ascii_case("BOOT=") {
            let mut v = line[5..].trim();
            if let Some(rest) = v
                .strip_prefix("cdrom:")
                .or_else(|| v.strip_prefix("cdrom0:"))
            {
                v = rest;
            }
            let v = v.trim_start_matches(['\\', '/']);
            let v = v.split(';').next().unwrap_or(v);
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn read_psx_exe(src: &mut dyn SectorSource, file: &IsoFile) -> Result<Option<PsxExeInfo>> {
    if file.size < 0x800 || file.is_dir {
        return Ok(None);
    }
    let head = read_bytes(src, file.lba, 0x800, 0x800)?;
    if &head[..8] != b"PS-X EXE" {
        return Ok(None);
    }
    let entry = u32_le(&head, 0x10)?;
    let text_addr = u32_le(&head, 0x18)?;
    let text_size = u32_le(&head, 0x1C)?;
    let load_addr = 0x8000_0000u32.wrapping_add(text_addr);
    Ok(Some(PsxExeInfo {
        entry,
        text_addr,
        text_size,
        load_addr,
    }))
}

fn hash_iso_file(src: &mut dyn SectorSource, file: &IsoFile) -> Result<String> {
    let mut h = Sha256::new();
    let mut remaining = file.size as u64;
    let mut lba = file.lba;
    while remaining > 0 {
        let sec = src.read_user_sector(lba)?;
        let n = remaining.min(2048) as usize;
        h.update(&sec[..n]);
        remaining -= n as u64;
        lba = lba
            .checked_add(1)
            .ok_or_else(|| Error::range("LBA desbordado al hashear"))?;
    }
    Ok(hex::encode(h.finalize()))
}

fn hash_dat_member(src: &mut dyn SectorSource, dat_lba: u32, entry: &DirEntry) -> Result<String> {
    let mut h = Sha256::new();
    let abs = dat_lba as u64 * 2048 + entry.offset as u64;
    let mut lba = (abs / 2048) as u32;
    let mut skip = (abs % 2048) as usize;
    let mut remaining = entry.size as u64;
    while remaining > 0 {
        let sec = src.read_user_sector(lba)?;
        let avail = 2048 - skip;
        let n = remaining.min(avail as u64) as usize;
        h.update(&sec[skip..skip + n]);
        remaining -= n as u64;
        skip = 0;
        lba = lba
            .checked_add(1)
            .ok_or_else(|| Error::range("LBA desbordado al hashear miembro"))?;
    }
    Ok(hex::encode(h.finalize()))
}

/// Re-export usado por `extract`.
pub use crate::iso9660::extent_end;

/// Helper público para tests: recorrer un directorio raíz concreto.
pub fn root_record(iso: &Iso) -> &DirRecord {
    &iso.volume.root
}
