//! Fuentes de sectores: BIN/CUE/ISO y PBP.

use crate::error::{Error, Result};
use crate::pbp::PbpSource;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const USER_SECTOR_SIZE: usize = 2048;

pub trait SectorSource {
    fn sector_count(&self) -> u32;
    fn sector_size(&self) -> u32;
    fn read_user_sector(&mut self, lba: u32) -> Result<[u8; USER_SECTOR_SIZE]>;
    fn read_raw_sector(&mut self, lba: u32) -> Result<Vec<u8>>;
}

/// Imagen BIN/ISO en disco.
pub struct BinSource {
    file: File,
    path: PathBuf,
    sector_size: u32,
    user_offset: u32,
    sectors: u32,
}

impl BinSource {
    pub fn open(path: &Path, sector_size_hint: Option<u32>) -> Result<Self> {
        let file = File::open(path).map_err(|e| Error::io_path(path, e))?;
        let size = file.metadata()?.len();
        let sector_size = match sector_size_hint {
            Some(s) => {
                if !matches!(s, 2048 | 2336 | 2352) {
                    return Err(Error::unsupported(format!("tamaño de sector {s}")));
                }
                s
            }
            None => detect_sector_size(path)?,
        };
        if size == 0 || size % sector_size as u64 != 0 {
            return Err(Error::truncated(format!(
                "{}: tamaño {size} no es múltiplo de {sector_size}",
                path.display()
            )));
        }
        let sectors = u32::try_from(size / sector_size as u64)
            .map_err(|_| Error::range("imagen con demasiados sectores"))?;

        let user_offset = match sector_size {
            2048 => 0,
            2336 => 8,
            2352 => {
                let mut head = [0u8; 16];
                let mut f = file.try_clone()?;
                f.seek(SeekFrom::Start(0))?;
                f.read_exact(&mut head)?;
                match head[15] {
                    1 => 16,
                    2 => 24,
                    other => {
                        return Err(Error::format(format!(
                            "sector 0 con modo {other} desconocido"
                        )))
                    }
                }
            }
            _ => unreachable!(),
        };

        Ok(Self {
            file,
            path: path.to_path_buf(),
            sector_size,
            user_offset,
            sectors,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(buf)?;
        Ok(())
    }
}

impl SectorSource for BinSource {
    fn sector_count(&self) -> u32 {
        self.sectors
    }

    fn sector_size(&self) -> u32 {
        self.sector_size
    }

    fn read_user_sector(&mut self, lba: u32) -> Result<[u8; USER_SECTOR_SIZE]> {
        if lba >= self.sectors {
            return Err(Error::range(format!(
                "sector {lba} fuera de la imagen ({} sectores)",
                self.sectors
            )));
        }
        let mut out = [0u8; USER_SECTOR_SIZE];
        let base = lba as u64 * self.sector_size as u64;
        let offset = base + self.user_offset as u64;
        self.read_at(offset, &mut out)?;
        Ok(out)
    }

    fn read_raw_sector(&mut self, lba: u32) -> Result<Vec<u8>> {
        if lba >= self.sectors {
            return Err(Error::range(format!(
                "sector {lba} fuera de la imagen ({} sectores)",
                self.sectors
            )));
        }
        let mut raw = vec![0u8; self.sector_size as usize];
        let base = lba as u64 * self.sector_size as u64;
        self.read_at(base, &mut raw)?;
        Ok(raw)
    }
}

impl SectorSource for PbpSource {
    fn sector_count(&self) -> u32 {
        PbpSource::sector_count(self)
    }

    fn sector_size(&self) -> u32 {
        2352
    }

    fn read_user_sector(&mut self, lba: u32) -> Result<[u8; USER_SECTOR_SIZE]> {
        PbpSource::read_user_sector(self, lba)
    }

    fn read_raw_sector(&mut self, lba: u32) -> Result<Vec<u8>> {
        PbpSource::read_raw_sector(self, lba)
    }
}

/// Detecta 2352/2336/2048 por sync y `CD001` en el sector 16.
pub fn detect_sector_size(path: &Path) -> Result<u32> {
    let mut f = File::open(path).map_err(|e| Error::io_path(path, e))?;
    let size = f.metadata()?.len();
    let mut head = [0u8; 16];
    if size >= 16 {
        f.read_exact(&mut head)?;
    }
    let sync = head[..12]
        == [
            0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
        ];
    if sync && size % 2352 == 0 {
        return Ok(2352);
    }
    for sector_size in [2336u32, 2048u32] {
        let pvd = 16 * sector_size as u64;
        if size >= pvd + 8 && size % sector_size as u64 == 0 {
            f.seek(SeekFrom::Start(pvd + 1))?;
            let mut magic = [0u8; 5];
            f.read_exact(&mut magic)?;
            if &magic == b"CD001" {
                return Ok(sector_size);
            }
        }
    }
    Err(Error::unsupported(format!(
        "{}: no se reconoce como BIN/CUE/ISO de PS1",
        path.display()
    )))
}
