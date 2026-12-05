//! Errores del decodificador y de la VM ASL.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("instrucción truncada en índice {index}: se necesitan {need} palabras y hay {have}")]
    TruncatedInstruction {
        index: usize,
        need: usize,
        have: usize,
    },

    #[error("opcode desconocido 0x{opcode:04X} en pc {pc} (dirección 0x{address:08X})")]
    UnknownOpcode {
        opcode: u16,
        pc: usize,
        address: u32,
    },

    #[error(
        "sin handler para opcode 0x{opcode:04X} ({name}) en pc {pc} (dirección 0x{address:08X})"
    )]
    NoHandler {
        opcode: u16,
        name: String,
        pc: usize,
        address: u32,
    },

    #[error("pc {pc} fuera de rango ({len} palabras)")]
    PcOutOfRange { pc: usize, len: usize },

    #[error("límite de pasos alcanzado en pc {pc} (dirección 0x{address:08X})")]
    StepLimit { pc: usize, address: u32 },

    #[error("tabla de opcodes: {0}")]
    Table(String),

    #[error("formato: {0}")]
    Format(String),

    #[error("pila: {0}")]
    Stack(String),

    #[error("E/S {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl Error {
    pub fn io_path(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
