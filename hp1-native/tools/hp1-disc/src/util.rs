//! Utilidades binarias y de nombres.

use crate::error::{Error, Result};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub fn u16_le(b: &[u8], off: usize) -> Result<u16> {
    let s = b
        .get(off..off + 2)
        .ok_or_else(|| Error::truncated(format!("se esperaban 2 bytes en 0x{off:x}")))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

pub fn u32_le(b: &[u8], off: usize) -> Result<u32> {
    let s = b
        .get(off..off + 4)
        .ok_or_else(|| Error::truncated(format!("se esperaban 4 bytes en 0x{off:x}")))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

pub fn u32_be(b: &[u8], off: usize) -> Result<u32> {
    let s = b
        .get(off..off + 4)
        .ok_or_else(|| Error::truncated(format!("se esperaban 4 bytes en 0x{off:x}")))?;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

/// Lee un campo ISO9660 "both-endian" (LE seguido de BE) y exige coincidencia.
pub fn both_u32(b: &[u8], off: usize) -> Result<u32> {
    let le = u32_le(b, off)?;
    let be = u32_be(b, off + 4)?;
    if le != be {
        return Err(Error::format(format!(
            "campo both-endian incoherente en 0x{off:x}: LE={le} BE={be}"
        )));
    }
    Ok(le)
}

pub fn both_u16(b: &[u8], off: usize) -> Result<u16> {
    let le = u16_le(b, off)?;
    let s = b
        .get(off + 2..off + 4)
        .ok_or_else(|| Error::truncated(format!("se esperaban 2 bytes en 0x{:x}", off + 2)))?;
    let be = u16::from_be_bytes([s[0], s[1]]);
    if le != be {
        return Err(Error::format(format!(
            "campo both-endian incoherente en 0x{off:x}: LE={le} BE={be}"
        )));
    }
    Ok(le)
}

/// Cadena ASCII terminada en NUL o hasta el final del slice.
pub fn cstr_ascii(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_string()
}

/// Cadena ASCII con espacios finales recortados.
pub fn ascii_trim(b: &[u8]) -> String {
    String::from_utf8_lossy(b).trim_end().to_string()
}

/// Sanea un nombre de archivo extraído del juego.
///
/// Rechaza rutas, separadores, nombres reservados y caracteres de control.
/// No se permite que un nombre vacío o "."/".." llegue al sistema de archivos.
pub fn sanitize_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::format("nombre de archivo vacío"));
    }
    if name.len() > 255 {
        return Err(Error::format("nombre de archivo demasiado largo"));
    }
    if name == "." || name == ".." {
        return Err(Error::format(format!("nombre reservado: {name}")));
    }
    if name.starts_with('.') {
        return Err(Error::format(format!("nombre oculto no permitido: {name}")));
    }
    for ch in name.chars() {
        if ch == '/' || ch == '\\' || ch == ':' || ch == '\0' {
            return Err(Error::format(format!(
                "nombre con separador o carácter prohibido: {name:?}"
            )));
        }
        if ch.is_control() {
            return Err(Error::format(format!(
                "nombre con carácter de control: {name:?}"
            )));
        }
    }
    Ok(name.to_string())
}

pub fn hex_upper(bytes: &[u8]) -> String {
    hex::encode_upper(bytes)
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = File::open(path).map_err(|e| Error::io_path(path, e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

pub fn read_exact_at(f: &mut File, offset: u64, buf: &mut [u8]) -> Result<()> {
    f.seek(SeekFrom::Start(offset))?;
    f.read_exact(buf)?;
    Ok(())
}

pub fn file_len(f: &File) -> Result<u64> {
    Ok(f.metadata()?.len())
}

/// Formatea bytes de forma legible sin separadores de miles dependientes de
/// la locale (para que los tests y los manifiestos sean deterministas).
pub fn fmt_bytes(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.2} GiB", n as f64 / (1u64 << 30) as f64)
    } else if n >= 1 << 20 {
        format!("{:.2} MiB", n as f64 / (1u64 << 20) as f64)
    } else if n >= 1 << 10 {
        format!("{:.1} KiB", n as f64 / 1024.0)
    } else {
        format!("{n} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_rejects_traversal() {
        assert!(sanitize_name("../evil").is_err());
        assert!(sanitize_name("a/b").is_err());
        assert!(sanitize_name("a\\b").is_err());
        assert!(sanitize_name("..").is_err());
        assert!(sanitize_name("").is_err());
        assert!(sanitize_name("AMERICAN.BIN").is_ok());
    }

    #[test]
    fn both_endian_rejects_mismatch() {
        let mut b = [0u8; 8];
        b[..4].copy_from_slice(&7u32.to_le_bytes());
        b[4..].copy_from_slice(&8u32.to_be_bytes());
        assert!(both_u32(&b, 0).is_err());
        b[4..].copy_from_slice(&7u32.to_be_bytes());
        assert_eq!(both_u32(&b, 0).unwrap(), 7);
    }
}
