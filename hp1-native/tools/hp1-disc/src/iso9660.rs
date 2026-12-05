//! Lectura segura de ISO9660 para discos PS1.

use crate::error::{Error, Result};
use crate::sector::{SectorSource, USER_SECTOR_SIZE};
use crate::util::{both_u16, both_u32, cstr_ascii, sanitize_name};

const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 10_000;
const MAX_PATH: usize = 512;
const MAX_DIR_BYTES: u32 = 4 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirRecord {
    pub lba: u32,
    pub size: u32,
    pub flags: u8,
    pub name: String,
}

impl DirRecord {
    fn parse(rec: &[u8]) -> Result<Self> {
        if rec.len() < 34 {
            return Err(Error::format("ISO9660: registro de directorio corto"));
        }
        let len = rec[0] as usize;
        if len < 34 || len > rec.len() {
            return Err(Error::format("ISO9660: longitud de registro inválida"));
        }
        let name_len = rec[32] as usize;
        if 33 + name_len > len {
            return Err(Error::format("ISO9660: nombre fuera del registro"));
        }
        let lba = both_u32(rec, 2)?;
        let size = both_u32(rec, 10)?;
        let flags = rec[25];
        let name = String::from_utf8_lossy(&rec[33..33 + name_len]).to_string();
        Ok(Self {
            lba,
            size,
            flags,
            name,
        })
    }

    pub fn is_dir(&self) -> bool {
        self.flags & 0x02 != 0
    }
}

#[derive(Debug, Clone)]
pub struct VolumeDescriptor {
    pub system_id: String,
    pub volume_id: String,
    pub volume_space_size: u32,
    pub logical_block_size: u16,
    pub root: DirRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsoFile {
    pub path: String,
    pub lba: u32,
    pub size: u32,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct Iso {
    pub volume: VolumeDescriptor,
    pub files: Vec<IsoFile>,
    pub observed_sectors: u32,
}

impl Iso {
    pub fn read(src: &mut dyn SectorSource) -> Result<Self> {
        let observed_sectors = src.sector_count();
        if observed_sectors <= 16 {
            return Err(Error::truncated(format!(
                "ISO9660: solo {observed_sectors} sectores"
            )));
        }
        let last = observed_sectors.min(40);
        let mut pvd = None;
        for lba in 16..last {
            let sec = src.read_user_sector(lba)?;
            if &sec[1..6] != b"CD001" {
                if lba == 16 {
                    return Err(Error::format(
                        "ISO9660: CD001 no encontrado en el sector 16",
                    ));
                }
                break;
            }
            match sec[0] {
                1 => {
                    pvd = Some((sec, lba));
                    break;
                }
                255 => break,
                _ => continue,
            }
        }
        let (pvd, _pvd_lba) = pvd.ok_or_else(|| Error::format("ISO9660: falta el PVD"))?;
        if pvd[6] != 1 {
            return Err(Error::format("ISO9660: versión de PVD no soportada"));
        }

        let logical_block_size = both_u16(&pvd, 128)?;
        if logical_block_size != USER_SECTOR_SIZE as u16 {
            return Err(Error::unsupported(format!(
                "ISO9660: logical block size {logical_block_size}"
            )));
        }
        let volume_space_size = both_u32(&pvd, 80)?;
        let system_id = cstr_ascii(&pvd[8..40]);
        let volume_id = cstr_ascii(&pvd[40..72]);
        let root = DirRecord::parse(&pvd[156..190])?;

        let mut files = Vec::new();
        walk_dir(src, &root, "", 0, &mut files)?;

        Ok(Self {
            volume: VolumeDescriptor {
                system_id,
                volume_id,
                volume_space_size,
                logical_block_size,
                root,
            },
            files,
            observed_sectors,
        })
    }

    pub fn find(&self, path: &str) -> Option<&IsoFile> {
        self.files
            .iter()
            .find(|f| f.path.eq_ignore_ascii_case(path))
    }

    pub fn find_first_with_suffix(&self, suffix: &str) -> Option<&IsoFile> {
        self.files.iter().find(|f| {
            !f.is_dir
                && f.path
                    .to_ascii_uppercase()
                    .ends_with(&suffix.to_ascii_uppercase())
        })
    }

    pub fn pvd_lba(&self) -> u32 {
        16
    }

    /// Comprueba si un archivo cabe en los sectores realmente presentes.
    pub fn available(&self, file: &IsoFile) -> bool {
        extent_end(file.lba, file.size) <= self.observed_sectors as u64
    }
}

pub fn extent_end(lba: u32, size: u32) -> u64 {
    let sectors = if size == 0 {
        0
    } else {
        (size as u64).div_ceil(USER_SECTOR_SIZE as u64)
    };
    lba as u64 + sectors
}

fn walk_dir(
    src: &mut dyn SectorSource,
    dir: &DirRecord,
    prefix: &str,
    depth: usize,
    out: &mut Vec<IsoFile>,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(Error::format(
            "ISO9660: profundidad de directorios excedida",
        ));
    }
    if out.len() > MAX_ENTRIES {
        return Err(Error::format("ISO9660: demasiadas entradas"));
    }
    let data = read_bytes(src, dir.lba, dir.size, MAX_DIR_BYTES)?;
    let mut i = 0usize;
    while i < data.len() {
        let len = data[i] as usize;
        if len == 0 {
            i = (i / USER_SECTOR_SIZE + 1) * USER_SECTOR_SIZE;
            continue;
        }
        if len < 34 || i + len > data.len() {
            return Err(Error::format("ISO9660: registro fuera del directorio"));
        }
        let rec = &data[i..i + len];
        let parsed = DirRecord::parse(rec)?;
        i += len;

        let name_bytes = &rec[33..33 + rec[32] as usize];
        if name_bytes.len() == 1 && (name_bytes[0] == 0 || name_bytes[0] == 1) {
            continue;
        }
        if parsed.flags & 0x80 != 0 {
            return Err(Error::unsupported(
                "ISO9660: archivo multi-extent no soportado",
            ));
        }
        let name = iso_name(name_bytes)?;
        let path = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        if path.len() > MAX_PATH {
            return Err(Error::format("ISO9660: ruta demasiado larga"));
        }
        if parsed.is_dir() {
            out.push(IsoFile {
                path: path.clone(),
                lba: parsed.lba,
                size: parsed.size,
                is_dir: true,
            });
            walk_dir(src, &parsed, &path, depth + 1, out)?;
        } else {
            out.push(IsoFile {
                path,
                lba: parsed.lba,
                size: parsed.size,
                is_dir: false,
            });
        }
        if out.len() > MAX_ENTRIES {
            return Err(Error::format("ISO9660: demasiadas entradas"));
        }
    }
    Ok(())
}

fn iso_name(bytes: &[u8]) -> Result<String> {
    let mut s = cstr_ascii(bytes);
    if let Some(pos) = s.find(';') {
        s.truncate(pos);
    }
    let s = s.trim().to_string();
    if s.is_empty() {
        return Err(Error::format("ISO9660: nombre vacío"));
    }
    sanitize_name(&s).map_err(|_| Error::format(format!("ISO9660: nombre inválido {s:?}")))
}

/// Lee `size` bytes de datos de usuario a partir de `lba`.
pub fn read_bytes(src: &mut dyn SectorSource, lba: u32, size: u32, max: u32) -> Result<Vec<u8>> {
    if size > max {
        return Err(Error::range(format!(
            "lectura de {size} bytes excede el límite {max}"
        )));
    }
    let sectors = if size == 0 {
        0
    } else {
        (size as u64).div_ceil(USER_SECTOR_SIZE as u64)
    };
    let end = lba as u64 + sectors;
    if end > src.sector_count() as u64 {
        return Err(Error::truncated(format!(
            "lectura LBA {lba}+{sectors} excede {} sectores",
            src.sector_count()
        )));
    }
    let mut out = vec![0u8; size as usize];
    let mut written = 0usize;
    let mut current = lba;
    while written < out.len() {
        let sec = src.read_user_sector(current)?;
        let n = (out.len() - written).min(USER_SECTOR_SIZE);
        out[written..written + n].copy_from_slice(&sec[..n]);
        written += n;
        current += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extent_math() {
        assert_eq!(extent_end(0, 0), 0);
        assert_eq!(extent_end(10, 1), 11);
        assert_eq!(extent_end(10, 2048), 11);
        assert_eq!(extent_end(10, 2049), 12);
    }
}
