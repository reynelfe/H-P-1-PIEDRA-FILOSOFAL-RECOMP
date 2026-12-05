//! Tabla de opcodes ASL.
//!
//! Se carga desde TSV para no fijar en el código nombres o tamaños que aún no
//! están verificados. El formato acepta la tabla de las notas
//! (`opcode`, `extra_words`, `handler_address`, `name`) y alias habituales.

use crate::error::{Error, Result};
use std::collections::HashMap;

pub const MAX_OPCODES: usize = 4096;
pub const MAX_EXTRA_WORDS: u8 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpcodeSpec {
    pub opcode: u16,
    pub name: String,
    pub extra_words: u8,
    pub handler_address: Option<u32>,
    pub status: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Default)]
pub struct OpcodeTable {
    specs: HashMap<u16, OpcodeSpec>,
}

impl OpcodeTable {
    pub fn parse_tsv(input: &str) -> Result<Self> {
        let lines: Vec<(usize, &str)> = input
            .lines()
            .enumerate()
            .map(|(i, l)| (i + 1, l.trim_end_matches('\r')))
            .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .collect();
        let (header_line_no, header_line) = lines
            .first()
            .ok_or_else(|| Error::Table("tabla vacía".to_string()))?;
        let headers: Vec<String> = header_line.split('\t').map(normalize_header).collect();

        let opcode_idx = find_column(&headers, &["opcode", "code", "number", "num"])
            .ok_or_else(|| Error::Table("falta la columna opcode".to_string()))?;
        let extra_idx = find_column(&headers, &["extra_words", "extra", "operands"]);
        let handler_idx = find_column(&headers, &["handler_address", "handler", "addr"]);
        let name_idx = find_column(&headers, &["name", "mnemonic"]);
        let status_idx = find_column(&headers, &["status"]);
        let confidence_idx = find_column(&headers, &["confidence"]);

        let max_idx = [
            Some(opcode_idx),
            extra_idx,
            handler_idx,
            name_idx,
            status_idx,
            confidence_idx,
        ]
        .into_iter()
        .flatten()
        .max()
        .unwrap_or(opcode_idx);

        let mut specs = HashMap::new();
        for (line_no, line) in lines.iter().skip(1) {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() <= max_idx {
                return Err(Error::Table(format!(
                    "línea {line_no}: se esperaban {} columnas y hay {}",
                    max_idx + 1,
                    cols.len()
                )));
            }

            let opcode = parse_u32(cols[opcode_idx], *line_no, "opcode")?;
            if opcode > 0xFFFF {
                return Err(Error::Table(format!(
                    "línea {line_no}: opcode 0x{opcode:X} excede 16 bits"
                )));
            }
            let extra = match extra_idx {
                Some(i) => parse_u32(cols[i], *line_no, "extra_words")?,
                None => 0,
            };
            if extra > MAX_EXTRA_WORDS as u32 {
                return Err(Error::Table(format!(
                    "línea {line_no}: extra_words {extra} excede {MAX_EXTRA_WORDS}"
                )));
            }
            let handler_address = match handler_idx {
                Some(i) if !cols[i].trim().is_empty() => {
                    Some(parse_u32(cols[i], *line_no, "handler_address")?)
                }
                _ => None,
            };
            let name = optional_text(&cols, name_idx, &format!("OP_0x{opcode:04X}"));
            let status = optional_text(&cols, status_idx, "unknown");
            let confidence = optional_text(&cols, confidence_idx, "unverified");

            if specs.len() >= MAX_OPCODES {
                return Err(Error::Table(format!(
                    "la tabla excede {MAX_OPCODES} opcodes"
                )));
            }
            let spec = OpcodeSpec {
                opcode: opcode as u16,
                name,
                extra_words: extra as u8,
                handler_address,
                status,
                confidence,
            };
            if specs.insert(spec.opcode, spec).is_some() {
                return Err(Error::Table(format!(
                    "línea {line_no}: opcode duplicado 0x{opcode:04X}"
                )));
            }
        }

        if specs.is_empty() {
            return Err(Error::Table(format!(
                "la tabla de la línea {header_line_no} no tiene opcodes"
            )));
        }
        Ok(Self { specs })
    }

    pub fn get(&self, opcode: u16) -> Option<&OpcodeSpec> {
        self.specs.get(&opcode)
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &OpcodeSpec> {
        self.specs.values()
    }
}

fn normalize_header(s: &str) -> String {
    s.trim()
        .trim_start_matches('\u{feff}')
        .to_ascii_lowercase()
        .replace(' ', "_")
}

fn find_column(headers: &[String], aliases: &[&str]) -> Option<usize> {
    headers.iter().position(|h| aliases.contains(&h.as_str()))
}

fn parse_u32(s: &str, line: usize, what: &str) -> Result<u32> {
    let s = s.trim();
    if s.is_empty() {
        return Err(Error::Table(format!("línea {line}: {what} vacío")));
    }
    let (radix, digits) = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(d) => (16, d),
        None => (10, s),
    };
    u32::from_str_radix(digits, radix)
        .map_err(|_| Error::Table(format!("línea {line}: {what} inválido {s:?}")))
}

fn optional_text(cols: &[&str], idx: Option<usize>, default: &str) -> String {
    idx.map(|i| cols[i].trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(default)
        .to_string()
}
