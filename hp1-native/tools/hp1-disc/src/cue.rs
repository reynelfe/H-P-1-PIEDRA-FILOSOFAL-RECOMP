//! Lector mínimo de hojas CUE para discos PS1.

use crate::error::{Error, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct CueTrack {
    pub number: u8,
    pub mode: String,
    pub sector_size: u32,
    pub index01: u32,
    pub file: String,
}

#[derive(Debug, Clone)]
pub struct CueSheet {
    pub path: PathBuf,
    pub data_track: CueTrack,
    pub tracks: Vec<CueTrack>,
}

impl CueSheet {
    pub fn parse(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).map_err(|e| Error::io_path(path, e))?;
        let mut tracks = Vec::new();
        let mut current_file: Option<String> = None;
        let mut current_track: Option<CueTrack> = None;

        for (line_no, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with("REM") {
                continue;
            }
            let upper = line.to_ascii_uppercase();
            if upper.starts_with("FILE ") {
                if let Some(t) = current_track.take() {
                    tracks.push(t);
                }
                let (name, _kind) = parse_file_line(line).ok_or_else(|| {
                    Error::format(format!("CUE: línea {}: FILE mal formado", line_no + 1))
                })?;
                current_file = Some(name);
            } else if upper.starts_with("TRACK ") {
                if let Some(t) = current_track.take() {
                    tracks.push(t);
                }
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 3 {
                    return Err(Error::format(format!(
                        "CUE: línea {}: TRACK mal formado",
                        line_no + 1
                    )));
                }
                let number: u8 = parts[1].parse().map_err(|_| {
                    Error::format(format!("CUE: línea {}: número de pista", line_no + 1))
                })?;
                let mode = parts[2].to_string();
                let sector_size = mode
                    .split_once('/')
                    .and_then(|(_, s)| s.parse::<u32>().ok())
                    .unwrap_or(2352);
                if !matches!(sector_size, 2048 | 2336 | 2352) {
                    return Err(Error::unsupported(format!(
                        "CUE: tamaño de sector {sector_size} en pista {number}"
                    )));
                }
                let file = current_file.clone().ok_or_else(|| {
                    Error::format(format!("CUE: línea {}: TRACK sin FILE", line_no + 1))
                })?;
                current_track = Some(CueTrack {
                    number,
                    mode,
                    sector_size,
                    index01: 0,
                    file,
                });
            } else if upper.starts_with("INDEX ") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 3 {
                    return Err(Error::format(format!(
                        "CUE: línea {}: INDEX mal formado",
                        line_no + 1
                    )));
                }
                if parts[1] != "01" {
                    continue;
                }
                let lba = parse_msf(parts[2]).ok_or_else(|| {
                    Error::format(format!("CUE: línea {}: MSF inválido", line_no + 1))
                })?;
                if let Some(t) = current_track.as_mut() {
                    t.index01 = lba;
                }
            }
        }
        if let Some(t) = current_track.take() {
            tracks.push(t);
        }
        if tracks.is_empty() {
            return Err(Error::format("CUE: no contiene pistas"));
        }

        let data_track = tracks
            .iter()
            .find(|t| {
                t.mode.to_ascii_uppercase().starts_with("MODE1")
                    || t.mode.to_ascii_uppercase().starts_with("MODE2")
            })
            .cloned()
            .ok_or_else(|| Error::unsupported("CUE: no hay pista de datos MODE1/MODE2"))?;

        if data_track.index01 != 0 {
            return Err(Error::unsupported(format!(
                "CUE: la pista de datos empieza en LBA {} (solo se admite 0)",
                data_track.index01
            )));
        }

        Ok(Self {
            path: path.to_path_buf(),
            data_track,
            tracks,
        })
    }

    /// Ruta del archivo BIN de la pista de datos, relativa al CUE.
    pub fn data_file(&self) -> Result<PathBuf> {
        let base = self
            .path
            .parent()
            .ok_or_else(|| Error::format("CUE: ruta sin directorio padre"))?;
        // Normaliza separadores de Windows en hojas CUE creadas en otros
        // sistemas; en Linux `\` sería un carácter literal.
        let normalized = self.data_track.file.replace('\\', "/");
        let candidate = base.join(&normalized);
        if candidate.exists() {
            return Ok(candidate);
        }
        // Si el CUE usa una ruta absoluta, join ya la respeta.
        let direct = PathBuf::from(&normalized);
        if direct.exists() {
            return Ok(direct);
        }
        Err(Error::format(format!(
            "CUE: no se encuentra el BIN {:?}",
            candidate
        )))
    }
}

fn parse_file_line(line: &str) -> Option<(String, String)> {
    let rest = line.trim_start_matches("FILE").trim();
    if rest.is_empty() {
        return None;
    }
    if let Some(stripped) = rest.strip_prefix('"') {
        let end = stripped.find('"')?;
        let name = stripped[..end].to_string();
        let kind = stripped[end + 1..].trim().to_string();
        Some((name, kind))
    } else {
        let mut parts = rest.splitn(2, char::is_whitespace);
        let name = parts.next()?.to_string();
        let kind = parts.next().unwrap_or("").trim().to_string();
        Some((name, kind))
    }
}

pub fn parse_msf(s: &str) -> Option<u32> {
    let mut it = s.split(':');
    let mm: u32 = it.next()?.parse().ok()?;
    let ss: u32 = it.next()?.parse().ok()?;
    let ff: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() || ss >= 60 || ff >= 75 {
        return None;
    }
    Some(mm * 4500 + ss * 75 + ff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msf() {
        assert_eq!(parse_msf("00:00:00"), Some(0));
        assert_eq!(parse_msf("00:02:00"), Some(150));
        assert_eq!(parse_msf("01:00:00"), Some(4500));
        assert_eq!(parse_msf("00:60:00"), None);
        assert_eq!(parse_msf("00:00:75"), None);
    }
}
