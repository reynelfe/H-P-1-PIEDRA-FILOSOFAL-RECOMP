//! Errores de la herramienta.
//!
//! Todos los parsers devuelven `Result`; no se usa `panic!` para entradas
//! malformadas. Los mensajes incluyen contexto suficiente para diagnosticar
//! sin volcar datos del juego.

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("error de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("formato inválido: {0}")]
    Format(String),

    #[error("entrada truncada: {0}")]
    Truncated(String),

    #[error("no soportado: {0}")]
    Unsupported(String),

    #[error("fuera de rango: {0}")]
    Range(String),

    #[error("versión desconocida: {0}")]
    UnknownVersion(String),
}

impl Error {
    pub fn format(msg: impl Into<String>) -> Self {
        Self::Format(msg.into())
    }

    pub fn truncated(msg: impl Into<String>) -> Self {
        Self::Truncated(msg.into())
    }

    pub fn unsupported(msg: impl Into<String>) -> Self {
        Self::Unsupported(msg.into())
    }

    pub fn range(msg: impl Into<String>) -> Self {
        Self::Range(msg.into())
    }

    pub fn io_path(path: &Path, source: std::io::Error) -> Self {
        Self::Io(std::io::Error::new(
            source.kind(),
            format!("{}: {source}", path.display()),
        ))
    }
}

pub type Result<T> = std::result::Result<T, Error>;
