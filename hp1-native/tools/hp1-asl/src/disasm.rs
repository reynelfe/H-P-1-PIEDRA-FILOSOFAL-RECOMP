//! Desensamblador ASL.

use crate::decoder::Insn;
use crate::error::{Error, Result};
use crate::table::OpcodeTable;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DisasmLine {
    pub index: usize,
    pub address: u32,
    pub word: u32,
    pub opcode: u16,
    pub imm: i16,
    pub extra: Vec<u32>,
    pub size_words: usize,
    pub name: String,
    pub known: bool,
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanResult {
    pub start_word: usize,
    pub known: usize,
    pub unknown: usize,
    pub reached_end: bool,
}

/// Busca el inicio de código más plausible tras una cabecera.
///
/// Heurística: prueba cada inicio hasta `max_start` y elige el que decodifica
/// más instrucciones conocidas sin opcodes desconocidos y llegando al final.
/// No sustituye la verificación contra el binario; sirve para scripts cuyo
/// encabezado tiene longitud variable.
pub fn scan_start(
    words: &[u32],
    table: &OpcodeTable,
    max_start: usize,
    min_known: usize,
) -> Option<ScanResult> {
    if words.is_empty() {
        return None;
    }
    let limit = max_start.min(words.len() - 1);
    let mut best: Option<ScanResult> = None;
    for start in 0..=limit {
        let mut i = start;
        let mut known = 0usize;
        let mut unknown = 0usize;
        while i < words.len() {
            let opcode = (words[i] & 0xFFFF) as u16;
            let Some(spec) = table.get(opcode) else {
                unknown += 1;
                break;
            };
            let step = 1 + spec.extra_words as usize;
            if i + step > words.len() {
                unknown += 1;
                break;
            }
            i += step;
            known += 1;
        }
        if unknown == 0 && i >= words.len() && known >= min_known {
            let candidate = ScanResult {
                start_word: start,
                known,
                unknown,
                reached_end: true,
            };
            let better = match best {
                None => true,
                Some(b) => {
                    candidate.known > b.known
                        || (candidate.known == b.known && candidate.start_word < b.start_word)
                }
            };
            if better {
                best = Some(candidate);
            }
        }
    }
    best
}

/// Desensambla `words` usando los tamaños de `table`.
///
/// Un opcode desconocido se emite como `OP_0xXXXX` con `known=false` y consume
/// una palabra. Esto evita detener el análisis, pero puede desincronizar si el
/// opcode desconocido realmente consume palabras extra; `--strict` permite
/// convertir cualquier opcode desconocido en error.
pub fn disassemble(
    words: &[u32],
    table: &OpcodeTable,
    base: u32,
    max_instructions: usize,
) -> Result<Vec<DisasmLine>> {
    let max = if max_instructions == 0 {
        usize::MAX
    } else {
        max_instructions
    };
    let mut lines = Vec::new();
    let mut index = 0usize;
    while index < words.len() && lines.len() < max {
        let word = words[index];
        let opcode = (word & 0xFFFF) as u16;
        let spec = table.get(opcode);
        let extra_words = spec.map(|s| s.extra_words as usize).unwrap_or(0);
        let insn = Insn::decode(words, index, extra_words)?;
        let (name, known, status) = match spec {
            Some(s) => (s.name.clone(), true, s.status.clone()),
            None => (format!("OP_0x{opcode:04X}"), false, "unknown".to_string()),
        };
        lines.push(DisasmLine {
            index,
            address: Insn::address(base, index),
            word,
            opcode,
            imm: insn.imm,
            extra: insn.extra.clone(),
            size_words: insn.size_words,
            name,
            known,
            status,
        });
        index = index
            .checked_add(insn.size_words)
            .ok_or_else(|| Error::Format("índice de desensamblado desbordado".to_string()))?;
    }
    Ok(lines)
}
