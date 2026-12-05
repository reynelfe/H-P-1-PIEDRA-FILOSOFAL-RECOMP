//! PARAM.SFO (PSF) del PBP.

use crate::error::{Error, Result};
use crate::util::{u16_le, u32_le};

pub const SFO_MAGIC: &[u8; 4] = b"\0PSF";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SfoValue {
    Text(String),
    U32(u32),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct SfoEntry {
    pub key: String,
    pub value: SfoValue,
}

#[derive(Debug, Clone, Default)]
pub struct Sfo {
    pub version: u32,
    pub entries: Vec<SfoEntry>,
}

impl Sfo {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 20 {
            return Err(Error::truncated("PARAM.SFO: cabecera incompleta"));
        }
        if &data[..4] != SFO_MAGIC {
            return Err(Error::format("PARAM.SFO: magic incorrecto"));
        }
        let version = u32_le(data, 4)?;
        let key_start = u32_le(data, 8)? as usize;
        let data_start = u32_le(data, 12)? as usize;
        let count = u32_le(data, 16)? as usize;

        if count > 256 {
            return Err(Error::format(format!(
                "PARAM.SFO: {count} entradas es demasiado"
            )));
        }
        if key_start > data.len() || data_start > data.len() {
            return Err(Error::truncated("PARAM.SFO: tabla fuera del archivo"));
        }
        let idx_end = 20usize
            .checked_add(
                count
                    .checked_mul(16)
                    .ok_or_else(|| Error::format("PARAM.SFO: desbordamiento de tabla"))?,
            )
            .ok_or_else(|| Error::format("PARAM.SFO: desbordamiento de tabla"))?;
        if idx_end > data.len() {
            return Err(Error::truncated("PARAM.SFO: índice fuera del archivo"));
        }

        let mut entries = Vec::with_capacity(count);
        for i in 0..count {
            let off = 20 + i * 16;
            let key_off = u16_le(data, off)? as usize;
            let fmt = u16_le(data, off + 2)?;
            let len = u32_le(data, off + 4)? as usize;
            let max_len = u32_le(data, off + 8)? as usize;
            let val_off = u32_le(data, off + 12)? as usize;

            let key_abs = key_start
                .checked_add(key_off)
                .ok_or_else(|| Error::format("PARAM.SFO: key offset desbordado"))?;
            if key_abs >= data.len() {
                return Err(Error::truncated("PARAM.SFO: clave fuera del archivo"));
            }
            let key_end = data[key_abs..]
                .iter()
                .position(|&c| c == 0)
                .map(|p| key_abs + p)
                .unwrap_or(data.len());
            let key = String::from_utf8_lossy(&data[key_abs..key_end]).to_string();

            if len > max_len {
                return Err(Error::format(format!(
                    "PARAM.SFO: {key}: longitud {len} > máximo {max_len}"
                )));
            }
            let val_abs = data_start
                .checked_add(val_off)
                .ok_or_else(|| Error::format("PARAM.SFO: value offset desbordado"))?;
            let val_end = val_abs
                .checked_add(len)
                .ok_or_else(|| Error::format("PARAM.SFO: value len desbordado"))?;
            if val_end > data.len() {
                return Err(Error::truncated(format!(
                    "PARAM.SFO: valor de {key} fuera del archivo"
                )));
            }
            let raw = &data[val_abs..val_end];

            let value = match fmt {
                0x0404 => {
                    if raw.len() != 4 {
                        return Err(Error::format(format!("PARAM.SFO: {key} debería ser u32")));
                    }
                    SfoValue::U32(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
                }
                0x0204 => {
                    let s = raw.split(|&c| c == 0).next().unwrap_or(raw);
                    SfoValue::Text(String::from_utf8_lossy(s).to_string())
                }
                _ => SfoValue::Bytes(raw.to_vec()),
            };
            entries.push(SfoEntry { key, value });
        }

        Ok(Self { version, entries })
    }

    pub fn get(&self, key: &str) -> Option<&SfoValue> {
        self.entries
            .iter()
            .find(|e| e.key.eq_ignore_ascii_case(key))
            .map(|e| &e.value)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(SfoValue::Text(s)) => Some(s),
            _ => None,
        }
    }

    pub fn u32(&self, key: &str) -> Option<u32> {
        match self.get(key) {
            Some(SfoValue::U32(v)) => Some(*v),
            _ => None,
        }
    }
}
