//! Codificación de instrucciones ASL.
//!
//! Una instrucción ocupa una palabra de 32 bits: opcode en los 16 bits bajos
//! e inmediato con signo en los 16 bits altos. Los opcodes pueden consumir
//! palabras extra (`extra_words`), que son datos, no instrucciones.

use crate::error::{Error, Result};

pub const WORD_BYTES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insn {
    pub word: u32,
    pub opcode: u16,
    pub imm: i16,
    pub extra: Vec<u32>,
    pub size_words: usize,
}

impl Insn {
    pub fn decode(words: &[u32], index: usize, extra_words: usize) -> Result<Self> {
        let word = *words
            .get(index)
            .ok_or_else(|| Error::TruncatedInstruction {
                index,
                need: 1 + extra_words,
                have: 0,
            })?;
        let need = 1usize
            .checked_add(extra_words)
            .ok_or_else(|| Error::Format("extra_words desbordado".to_string()))?;
        let end = index
            .checked_add(need)
            .ok_or_else(|| Error::Format("índice de instrucción desbordado".to_string()))?;
        if end > words.len() {
            return Err(Error::TruncatedInstruction {
                index,
                need,
                have: words.len().saturating_sub(index),
            });
        }
        Ok(Self {
            word,
            opcode: (word & 0xFFFF) as u16,
            imm: (word >> 16) as i16,
            extra: words[index + 1..end].to_vec(),
            size_words: need,
        })
    }

    pub fn address(base: u32, index: usize) -> u32 {
        base.wrapping_add((index as u32).wrapping_mul(WORD_BYTES as u32))
    }
}

/// Lee un archivo de bytecode little-endian.
pub fn read_words(bytes: &[u8]) -> Result<Vec<u32>> {
    if bytes.len() % WORD_BYTES != 0 {
        return Err(Error::Format(format!(
            "el bytecode tiene {} bytes, no múltiplo de {WORD_BYTES}",
            bytes.len()
        )));
    }
    Ok(bytes
        .chunks_exact(WORD_BYTES)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}
