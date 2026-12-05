//! VM de referencia para scripts ASL de Harry Potter PS1.
//!
//! Fase 1: decodificador, tabla de opcodes y núcleo de intérprete. La semántica
//! de los opcodes del juego se implementa en la fase 2 con evidencia y pruebas
//! diferenciales; este crate no inventa handlers.

pub mod decoder;
pub mod disasm;
pub mod error;
pub mod table;
pub mod vm;

pub use error::{Error, Result};
