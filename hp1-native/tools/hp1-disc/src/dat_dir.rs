//! POTTER.DIR / POTTER.DAT.
//!
//! `DIR` = u32 count + 20 bytes por entrada: nombre[12], size u32, offset u32.
//! Ver `docs/formats/potter-dat-dir.md`.

use crate::error::{Error, Result};
use crate::util::{sanitize_name, u32_le};
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

pub const DIR_HEADER_SIZE: usize = 4;
pub const DIR_ENTRY_SIZE: usize = 20;
pub const MAX_ENTRIES: usize = 65_536;
pub const MAX_DIR_BYTES: usize = 4 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub size: u32,
    pub offset: u32,
}

impl DirEntry {
    pub fn end(&self) -> u64 {
        self.offset as u64 + self.size as u64
    }
}

#[derive(Debug, Clone)]
pub struct PotterDir {
    pub entries: Vec<DirEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct DirValidation {
    pub out_of_range: Vec<String>,
    pub overlaps: Vec<String>,
    pub duplicates: Vec<String>,
    pub max_end: u64,
    pub total_size: u64,
}

impl PotterDir {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < DIR_HEADER_SIZE {
            return Err(Error::truncated("POTTER.DIR: cabecera incompleta"));
        }
        let count = u32_le(bytes, 0)? as usize;
        if count > MAX_ENTRIES {
            return Err(Error::format(format!(
                "POTTER.DIR: {count} entradas excede el máximo {MAX_ENTRIES}"
            )));
        }
        let need = count
            .checked_mul(DIR_ENTRY_SIZE)
            .and_then(|v| v.checked_add(DIR_HEADER_SIZE))
            .ok_or_else(|| Error::format("POTTER.DIR: desbordamiento de tamaño"))?;
        if need > bytes.len() {
            return Err(Error::truncated(format!(
                "POTTER.DIR: se necesitan {need} bytes y hay {}",
                bytes.len()
            )));
        }

        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let off = DIR_HEADER_SIZE + i * DIR_ENTRY_SIZE;
            let raw_name = &bytes[off..off + 12];
            let name_end = raw_name
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(raw_name.len());
            if name_end == 0 {
                return Err(Error::format(format!("POTTER.DIR: entrada {i} sin nombre")));
            }
            if raw_name[name_end..].iter().any(|&c| c != 0) {
                return Err(Error::format(format!(
                    "POTTER.DIR: entrada {i} con NUL interior"
                )));
            }
            let raw = std::str::from_utf8(&raw_name[..name_end]).map_err(|_| {
                Error::format(format!("POTTER.DIR: entrada {i} con nombre no ASCII"))
            })?;
            let name = sanitize_name(raw)
                .map_err(|e| Error::format(format!("POTTER.DIR: entrada {i}: {e}")))?;
            let size = u32_le(bytes, off + 12)?;
            let offset = u32_le(bytes, off + 16)?;
            entries.push(DirEntry { name, size, offset });
        }
        Ok(Self { entries })
    }

    pub fn parse_file(path: &std::path::Path) -> Result<Self> {
        let meta = std::fs::metadata(path).map_err(|e| Error::io_path(path, e))?;
        if meta.len() as usize > MAX_DIR_BYTES {
            return Err(Error::range(format!(
                "POTTER.DIR: {} bytes es demasiado",
                meta.len()
            )));
        }
        let bytes = std::fs::read(path).map_err(|e| Error::io_path(path, e))?;
        Self::parse(&bytes)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Valida rangos, solapamientos y duplicados contra el tamaño del DAT.
    pub fn validate(&self, dat_size: u32) -> DirValidation {
        let mut v = DirValidation::default();
        let mut seen = HashSet::new();
        let mut ranges: Vec<(u64, u64, &str)> = Vec::with_capacity(self.entries.len());

        for e in &self.entries {
            let end = e.end();
            v.max_end = v.max_end.max(end);
            v.total_size = v.total_size.saturating_add(e.size as u64);
            if end > dat_size as u64 {
                v.out_of_range
                    .push(format!("{}: fin 0x{end:x} > DAT 0x{dat_size:x}", e.name));
            }
            if !seen.insert(e.name.to_ascii_uppercase()) {
                v.duplicates.push(e.name.clone());
            }
            ranges.push((e.offset as u64, end, &e.name));
        }

        ranges.sort_by_key(|r| r.0);
        for w in ranges.windows(2) {
            let (_, prev_end, prev_name) = w[0];
            let (next_start, _, next_name) = w[1];
            if next_start < prev_end {
                v.overlaps.push(format!(
                    "{prev_name} y {next_name} se solapan en 0x{next_start:x}"
                ));
            }
        }
        v
    }

    pub fn find(&self, name: &str) -> Option<&DirEntry> {
        self.entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name))
    }
}

/// Marca si un miembro está completamente dentro de los bytes disponibles.
pub fn member_available(entry: &DirEntry, dat_available: u64) -> bool {
    entry.end() <= dat_available
}

/// Copia un miembro del DAT a un writer, verificando el tamaño.
pub fn copy_member<W: Write>(
    dat: &mut File,
    entry: &DirEntry,
    writer: &mut W,
    buffer_size: usize,
) -> Result<u64> {
    if buffer_size == 0 {
        return Err(Error::format("tamaño de buffer 0"));
    }
    dat.seek(SeekFrom::Start(entry.offset as u64))?;
    let mut remaining = entry.size as u64;
    let mut buf = vec![0u8; buffer_size.min(1 << 20)];
    let mut copied = 0u64;
    while remaining > 0 {
        let n = remaining.min(buf.len() as u64) as usize;
        dat.read_exact(&mut buf[..n])?;
        writer.write_all(&buf[..n])?;
        remaining -= n as u64;
        copied += n as u64;
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_dir(entries: &[(&str, u32, u32)]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (name, size, off) in entries {
            let mut n = [0u8; 12];
            let b = name.as_bytes();
            n[..b.len()].copy_from_slice(b);
            out.extend_from_slice(&n);
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&off.to_le_bytes());
        }
        out
    }

    #[test]
    fn parses_entries() {
        let d = synth_dir(&[("AMERICAN.BIN", 100, 0), ("T1L1M000.WAD", 2048, 2048)]);
        let dir = PotterDir::parse(&d).unwrap();
        assert_eq!(dir.entries.len(), 2);
        assert_eq!(dir.entries[1].name, "T1L1M000.WAD");
        let v = dir.validate(4096);
        assert!(v.out_of_range.is_empty());
        assert!(v.overlaps.is_empty());
        assert_eq!(v.max_end, 4096);
    }

    #[test]
    fn rejects_traversal_name() {
        let mut d = synth_dir(&[("..", 1, 0)]);
        d[4..6].copy_from_slice(b"..");
        assert!(PotterDir::parse(&d).is_err());
    }

    #[test]
    fn rejects_truncated() {
        let d = synth_dir(&[("A.BIN", 1, 0)]);
        assert!(PotterDir::parse(&d[..d.len() - 1]).is_err());
    }

    #[test]
    fn detects_overlap() {
        let d = synth_dir(&[("A.BIN", 100, 0), ("B.BIN", 100, 50)]);
        let dir = PotterDir::parse(&d).unwrap();
        let v = dir.validate(1024);
        assert_eq!(v.overlaps.len(), 1);
    }
}
