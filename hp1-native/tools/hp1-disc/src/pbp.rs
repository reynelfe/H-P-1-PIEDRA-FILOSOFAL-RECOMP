//! Contenedor PBP y sección PSISOIMG de PS1 Classics.
//!
//! Formato observado en SLUS-01415 (ver `docs/formats/pbp.md`). El lector es
//! estricto: cualquier incoherencia se rechaza en vez de producir datos
//! silenciosamente corruptos.

use crate::error::{Error, Result};
use crate::sfo::Sfo;
use crate::util::{cstr_ascii, read_exact_at, u16_le, u32_le};
use sha1::{Digest, Sha1};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const PBP_MAGIC: &[u8; 4] = b"\0PBP";
pub const PSISOIMG_MAGIC: &[u8; 12] = b"PSISOIMG0000";
pub const STARTDAT_MAGIC: &[u8; 8] = b"STARTDAT";

pub const SECTION_NAMES: [&str; 8] = [
    "PARAM.SFO",
    "ICON0.PNG",
    "ICON1.PMF",
    "PIC0.PNG",
    "PIC1.PNG",
    "SND0.AT3",
    "DATA.PSP",
    "DATA.PSX",
];

pub const PBP_HEADER_SIZE: u64 = 40;
pub const PSX_DATA_OFFSET: u64 = 0x100000;
pub const BLOCK_TABLE_OFFSET: usize = 0x4000;
pub const BLOCK_ENTRY_SIZE: usize = 0x20;
pub const MAX_BLOCKS: usize = (PSX_DATA_OFFSET as usize - BLOCK_TABLE_OFFSET) / BLOCK_ENTRY_SIZE;
pub const SECTOR_SIZE: usize = 2352;
pub const SECTORS_PER_BLOCK: u32 = 16;
pub const BLOCK_SIZE: usize = 0x9300;
pub const DISC_ID_OFFSET: usize = 0x400;
pub const TITLE_OFFSET: usize = 0x122C;
pub const TITLE_MAX: usize = 256;
pub const MAX_COMPRESSED_BLOCK: u16 = 0x9400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PbpSection {
    pub index: usize,
    pub name: &'static str,
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub index: usize,
    pub offset: u32,
    pub size: u16,
    pub force: u16,
    pub sha1_prefix: [u8; 16],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartDat {
    pub offset: u64,
    pub available: u64,
    pub header_size: u32,
    pub data_size: u32,
}

impl StartDat {
    pub fn expected_size(&self) -> u64 {
        (self.header_size as u64).saturating_add(self.data_size as u64)
    }

    pub fn complete(&self) -> bool {
        self.available >= self.expected_size()
    }
}

#[derive(Debug, Clone)]
pub struct PsxImage {
    pub section_offset: u64,
    pub section_size: u32,
    pub disc_id: String,
    pub title: Option<String>,
    pub blocks: Vec<Block>,
    pub data_offset: u64,
    pub observed_sectors: u32,
    pub start_dat: Option<StartDat>,
}

#[derive(Debug, Clone)]
pub struct Pbp {
    pub file_size: u64,
    pub version: u32,
    pub sections: [PbpSection; 8],
    pub sfo: Sfo,
    pub psx: Option<PsxImage>,
}

impl Pbp {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let file_size = file.metadata()?.len();
        if file_size < PBP_HEADER_SIZE {
            return Err(Error::truncated("PBP: archivo más pequeño que la cabecera"));
        }
        let mut header = [0u8; PBP_HEADER_SIZE as usize];
        read_exact_at(&mut file, 0, &mut header)?;
        if &header[..4] != PBP_MAGIC {
            return Err(Error::format("PBP: magic \\0PBP no encontrado"));
        }
        let version = u32_le(&header, 4)?;
        let mut offsets = [0u32; 8];
        for (i, off) in offsets.iter_mut().enumerate() {
            *off = u32_le(&header, 8 + i * 4)?;
            if (*off as u64) > file_size {
                return Err(Error::range(format!(
                    "PBP: sección {i} empieza fuera del archivo"
                )));
            }
        }
        for i in 1..8 {
            if offsets[i] < offsets[i - 1] {
                return Err(Error::format("PBP: offsets de sección no monótonos"));
            }
        }

        let mut sections = [PbpSection {
            index: 0,
            name: "",
            offset: 0,
            size: 0,
        }; 8];
        for i in 0..8 {
            let start = offsets[i] as u64;
            let end = if i == 7 {
                file_size
            } else {
                offsets[i + 1] as u64
            };
            let size = end.saturating_sub(start);
            if size > u32::MAX as u64 {
                return Err(Error::range("PBP: sección demasiado grande"));
            }
            sections[i] = PbpSection {
                index: i,
                name: SECTION_NAMES[i],
                offset: offsets[i],
                size: size as u32,
            };
        }

        let sfo_sec = &sections[0];
        if sfo_sec.size > 1 << 20 {
            return Err(Error::range("PBP: PARAM.SFO inusualmente grande"));
        }
        let mut sfo_data = vec![0u8; sfo_sec.size as usize];
        read_exact_at(&mut file, sfo_sec.offset as u64, &mut sfo_data)?;
        let sfo = Sfo::parse(&sfo_data)?;

        let psx = {
            let sec = &sections[7];
            let mut magic = [0u8; 12];
            if sec.size as usize >= 12 {
                read_exact_at(&mut file, sec.offset as u64, &mut magic)?;
            }
            if &magic == PSISOIMG_MAGIC {
                Some(parse_psx(&mut file, sec.offset as u64, file_size)?)
            } else {
                None
            }
        };

        Ok(Self {
            file_size,
            version,
            sections,
            sfo,
            psx,
        })
    }

    pub fn section(&self, index: usize) -> Option<&PbpSection> {
        self.sections.get(index)
    }
}

fn parse_psx(file: &mut File, section_offset: u64, file_size: u64) -> Result<PsxImage> {
    let mut head = [0u8; 0x500];
    read_exact_at(file, section_offset, &mut head)?;
    if &head[..12] != PSISOIMG_MAGIC {
        return Err(Error::format("PSISOIMG: magic incorrecto"));
    }
    let section_size = u32_le(&head, 0x0C)?;
    if section_size < PSX_DATA_OFFSET as u32 {
        return Err(Error::truncated(format!(
            "PSISOIMG: section_size 0x{section_size:x} menor que 0x{PSX_DATA_OFFSET:x}"
        )));
    }
    let section_end = section_offset
        .checked_add(section_size as u64)
        .ok_or_else(|| Error::range("PSISOIMG: desbordamiento de sección"))?;
    if section_end > file_size {
        return Err(Error::truncated(
            "PSISOIMG: section_size apunta más allá del archivo",
        ));
    }

    let disc_id = cstr_ascii(&head[DISC_ID_OFFSET..DISC_ID_OFFSET + 16]);
    if disc_id.is_empty() {
        return Err(Error::format("PSISOIMG: disc_id vacío"));
    }

    // Título en la zona especial (observado en 0x122C).
    let mut title_buf = [0u8; TITLE_MAX];
    let title = read_exact_at(file, section_offset + TITLE_OFFSET as u64, &mut title_buf)
        .ok()
        .and_then(|_| {
            let s = cstr_ascii(&title_buf);
            if s.len() >= 3 && s.chars().all(|c| (' '..='~').contains(&c)) {
                Some(s)
            } else {
                None
            }
        });

    // Tabla de bloques: se lee el área completa (máximo 1 MiB) de una vez.
    let table_addr = section_offset + BLOCK_TABLE_OFFSET as u64;
    let table_capacity_bytes = (section_size as u64)
        .saturating_sub(BLOCK_TABLE_OFFSET as u64)
        .min(PSX_DATA_OFFSET - BLOCK_TABLE_OFFSET as u64);
    let table_capacity = (table_capacity_bytes as usize) / BLOCK_ENTRY_SIZE;
    if table_capacity == 0 {
        return Err(Error::truncated("PSISOIMG: no cabe la tabla de bloques"));
    }
    let mut table = vec![0u8; table_capacity * BLOCK_ENTRY_SIZE];
    read_exact_at(file, table_addr, &mut table)?;

    let mut blocks = Vec::new();
    let mut expected_offset: u64 = 0;
    for i in 0..table_capacity {
        let off = i * BLOCK_ENTRY_SIZE;
        let block_offset = u32_le(&table, off)?;
        let block_size = u16_le(&table, off + 4)?;
        let force = u16_le(&table, off + 6)?;
        if block_offset == 0 && block_size == 0 {
            break;
        }
        if block_size == 0 || block_size > MAX_COMPRESSED_BLOCK {
            return Err(Error::format(format!(
                "PSISOIMG: bloque {i} con tamaño comprimido inválido ({block_size})"
            )));
        }
        if block_offset as u64 != expected_offset {
            return Err(Error::format(format!(
                "PSISOIMG: bloque {i} no contiguo (offset {} != {})",
                block_offset, expected_offset
            )));
        }
        if force > 2 {
            return Err(Error::format(format!(
                "PSISOIMG: bloque {i} con modo force desconocido ({force})"
            )));
        }
        let mut sha1_prefix = [0u8; 16];
        sha1_prefix.copy_from_slice(&table[off + 8..off + 24]);
        blocks.push(Block {
            index: i,
            offset: block_offset,
            size: block_size,
            force,
            sha1_prefix,
        });
        expected_offset = expected_offset
            .checked_add(block_size as u64)
            .ok_or_else(|| Error::range("PSISOIMG: desbordamiento de offsets"))?;
    }
    if blocks.is_empty() {
        return Err(Error::truncated("PSISOIMG: tabla de bloques vacía"));
    }
    let data_offset = section_offset + PSX_DATA_OFFSET;
    let data_end = data_offset
        .checked_add(expected_offset)
        .ok_or_else(|| Error::range("PSISOIMG: desbordamiento de datos"))?;
    if data_end > section_end {
        return Err(Error::truncated(
            "PSISOIMG: los bloques exceden section_size",
        ));
    }

    let observed_sectors = (blocks.len() as u64)
        .checked_mul(SECTORS_PER_BLOCK as u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| Error::range("PSISOIMG: demasiados sectores"))?;

    // STARTDAT: sección opcional justo después de PSISOIMG.
    let start_dat = if section_end + 24 <= file_size {
        let mut sd = [0u8; 24];
        read_exact_at(file, section_end, &mut sd)?;
        if &sd[..8] == STARTDAT_MAGIC {
            let header_size = u32_le(&sd, 0x10)?;
            let data_size = u32_le(&sd, 0x14)?;
            let available = file_size - section_end;
            Some(StartDat {
                offset: section_end,
                available,
                header_size,
                data_size,
            })
        } else {
            None
        }
    } else {
        None
    };

    Ok(PsxImage {
        section_offset,
        section_size,
        disc_id,
        title,
        blocks,
        data_offset,
        observed_sectors,
        start_dat,
    })
}

/// Fuente de sectores respaldada por un PBP. Descomprime bajo demanda y cachea
/// el último bloque para lecturas secuenciales.
pub struct PbpSource {
    file: File,
    pub psx: PsxImage,
    cache: Option<(usize, Vec<u8>)>,
}

impl PbpSource {
    pub fn new(file: File, psx: PsxImage) -> Self {
        Self {
            file,
            psx,
            cache: None,
        }
    }

    pub fn open(path: &Path) -> Result<(Pbp, Self)> {
        let pbp = Pbp::open(path)?;
        let psx = pbp
            .psx
            .clone()
            .ok_or_else(|| Error::unsupported("PBP sin sección PSISOIMG"))?;
        let file = File::open(path)?;
        Ok((pbp, Self::new(file, psx)))
    }

    fn load_block(&mut self, index: usize) -> Result<()> {
        if let Some((cached, _)) = &self.cache {
            if *cached == index {
                return Ok(());
            }
        }
        tracing::trace!(block = index, "descomprimiendo bloque PSISOIMG");
        let block = self
            .psx
            .blocks
            .get(index)
            .ok_or_else(|| Error::range(format!("bloque {index} fuera de la tabla")))?
            .clone();
        let mut compressed = vec![0u8; block.size as usize];
        read_exact_at(
            &mut self.file,
            self.psx.data_offset + block.offset as u64,
            &mut compressed,
        )?;

        let mut out = Vec::with_capacity(BLOCK_SIZE);
        let decoder = flate2::read::DeflateDecoder::new(&compressed[..]);
        let mut limited = decoder.take(BLOCK_SIZE as u64 + 1);
        limited.read_to_end(&mut out)?;
        if out.len() != BLOCK_SIZE {
            return Err(Error::format(format!(
                "PSISOIMG: bloque {index} descomprime a {} bytes (esperado {BLOCK_SIZE})",
                out.len()
            )));
        }

        if block.sha1_prefix != [0u8; 16] {
            let mut hasher = Sha1::new();
            hasher.update(&out);
            let digest = hasher.finalize();
            if digest[..16] != block.sha1_prefix {
                return Err(Error::format(format!(
                    "PSISOIMG: checksum del bloque {index} no coincide"
                )));
            }
        }

        match block.force {
            0 => {}
            1 => apply_force_header(&mut out, block.index),
            2 => {
                return Err(Error::unsupported(format!(
                    "PSISOIMG: bloque {index} usa force=2 (modo PSP), no soportado"
                )))
            }
            n => {
                return Err(Error::format(format!(
                    "PSISOIMG: bloque {index} con force desconocido ({n})"
                )))
            }
        }

        self.cache = Some((index, out));
        Ok(())
    }

    pub fn read_raw_sector(&mut self, lba: u32) -> Result<Vec<u8>> {
        if lba >= self.psx.observed_sectors {
            return Err(Error::range(format!(
                "sector {lba} fuera de la imagen ({} sectores)",
                self.psx.observed_sectors
            )));
        }
        let block = (lba / SECTORS_PER_BLOCK) as usize;
        let within = (lba % SECTORS_PER_BLOCK) as usize;
        self.load_block(block)?;
        let data = &self.cache.as_ref().expect("cache recién llenada").1;
        let off = within * SECTOR_SIZE;
        Ok(data[off..off + SECTOR_SIZE].to_vec())
    }

    pub fn read_user_sector(&mut self, lba: u32) -> Result<[u8; 2048]> {
        let raw = self.read_raw_sector(lba)?;
        let mode = raw[15];
        let user_off = match mode {
            1 => 16,
            2 => 24,
            other => {
                return Err(Error::format(format!(
                    "sector {lba}: modo {other} desconocido"
                )))
            }
        };
        let mut out = [0u8; 2048];
        out.copy_from_slice(&raw[user_off..user_off + 2048]);
        Ok(out)
    }

    pub fn sector_count(&self) -> u32 {
        self.psx.observed_sectors
    }
}

/// Aplica la cabecera fija de sector (force=1).
///
/// El LBA se deriva del índice de sector almacenado más el pregap de 2
/// segundos (150 sectores), que es la relación observada en las imágenes PS1.
/// Ver `docs/formats/pbp.md`.
fn apply_force_header(block: &mut [u8], block_index: usize) {
    for s in 0..SECTORS_PER_BLOCK as usize {
        let lba = block_index as u32 * SECTORS_PER_BLOCK + s as u32 + 150;
        let mm = (lba / 4500) as u8;
        let ss = ((lba / 75) % 60) as u8;
        let ff = (lba % 75) as u8;
        let off = s * SECTOR_SIZE;
        block[off] = 0x00;
        for b in &mut block[off + 1..off + 11] {
            *b = 0xFF;
        }
        block[off + 11] = 0x00;
        block[off + 12] = mm;
        block[off + 13] = ss;
        block[off + 14] = ff;
        // El byte 15 (modo) se conserva.
    }
}

/// Hash estable de la tabla de bloques, útil para comparar copias sin
/// exponer el contenido.
pub fn blocks_fingerprint(psx: &PsxImage) -> String {
    let mut h = sha2::Sha256::new();
    h.update((psx.blocks.len() as u32).to_le_bytes());
    for b in &psx.blocks {
        h.update(b.offset.to_le_bytes());
        h.update(b.size.to_le_bytes());
        h.update(b.force.to_le_bytes());
    }
    hex::encode(h.finalize())
}

/// Comprueba que el archivo empieza por el magic PBP.
pub fn looks_like_pbp(path: &Path) -> Result<bool> {
    let mut f = File::open(path)?;
    let mut magic = [0u8; 4];
    f.seek(SeekFrom::Start(0))?;
    if f.read(&mut magic)? < 4 {
        return Ok(false);
    }
    Ok(&magic == PBP_MAGIC)
}
