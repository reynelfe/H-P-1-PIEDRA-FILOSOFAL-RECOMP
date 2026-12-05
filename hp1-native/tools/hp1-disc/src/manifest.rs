//! Manifiesto JSON reproducible.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceInfo {
    pub kind: String,
    pub file_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_file: Option<String>,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PbpInfo {
    pub version: u32,
    pub section_size: u32,
    pub disc_id: String,
    pub blocks: usize,
    pub observed_sectors: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_dat_complete: Option<bool>,
    pub block_table_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CueInfo {
    pub tracks: usize,
    pub data_track: u8,
    pub data_mode: String,
    pub sector_size: u32,
    pub data_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PsxExeInfo {
    pub entry: u32,
    pub text_addr: u32,
    pub text_size: u32,
    pub load_addr: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileInfo {
    pub path: String,
    pub lba: u32,
    pub size: u32,
    pub is_dir: bool,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub psx_exe: Option<PsxExeInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Identification {
    pub platform: String,
    pub edition: String,
    pub region: String,
    pub serial: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub executable: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_executable: Option<String>,
    pub boot_file: String,
    pub compatibility: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiscInfo {
    pub volume_id: String,
    pub system_id: String,
    pub sector_size: u32,
    pub volume_space_sectors: u32,
    pub observed_sectors: u32,
    pub complete: bool,
    pub missing_sectors: u32,
    pub files: Vec<FileInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemberInfo {
    pub name: String,
    pub offset: u32,
    pub size: u32,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchiveInfo {
    pub dir_file: String,
    pub dat_file: String,
    pub entry_count: usize,
    pub dat_size: u32,
    pub dat_available: u64,
    pub members: Vec<MemberInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub schema_version: u32,
    pub tool: ToolInfo,
    pub source: SourceInfo,
    pub identification: Identification,
    pub disc: DiscInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pbp: Option<PbpInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<CueInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive: Option<ArchiveInfo>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl Manifest {
    pub fn new(
        source: SourceInfo,
        identification: Identification,
        disc: DiscInfo,
        archive: Option<ArchiveInfo>,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            tool: ToolInfo {
                name: "hp1-disc".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            source,
            identification,
            disc,
            pbp: None,
            cue: None,
            archive,
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        let mut s =
            serde_json::to_string_pretty(self).map_err(|e| Error::format(format!("JSON: {e}")))?;
        s.push('\n');
        Ok(s)
    }

    /// Comprobaciones de higiene: nada de rutas absolutas en campos
    /// publicables y esquema conocido.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error::format(format!(
                "manifiesto: schema_version {} no soportada",
                self.schema_version
            )));
        }
        let bad = |s: &str| s.starts_with('/') || s.starts_with('~') || s.contains(":\\");
        if bad(&self.source.file_name) {
            return Err(Error::format(
                "manifiesto: source.file_name parece una ruta absoluta",
            ));
        }
        if let Some(df) = &self.source.data_file {
            if bad(df) {
                return Err(Error::format(
                    "manifiesto: source.data_file parece una ruta absoluta",
                ));
            }
        }
        if let Some(cue) = &self.cue {
            if bad(&cue.data_file) {
                return Err(Error::format(
                    "manifiesto: cue.data_file parece una ruta absoluta",
                ));
            }
        }
        for f in &self.disc.files {
            if bad(&f.path) {
                return Err(Error::format(format!(
                    "manifiesto: ruta absoluta en {}",
                    f.path
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_absolute_paths() {
        let m = Manifest::new(
            SourceInfo {
                kind: "bin".into(),
                file_name: "/home/x/game.bin".into(),
                data_file: None,
                bytes: 1,
                sha256: None,
            },
            Identification {
                platform: "ps1".into(),
                edition: "x".into(),
                region: "PAL".into(),
                serial: "SLES-00000".into(),
                title: None,
                executable: "X.EXE".into(),
                main_executable: None,
                boot_file: "SYSTEM.CNF".into(),
                compatibility: "known".into(),
            },
            DiscInfo {
                volume_id: "X".into(),
                system_id: "PLAYSTATION".into(),
                sector_size: 2352,
                volume_space_sectors: 1,
                observed_sectors: 1,
                complete: true,
                missing_sectors: 0,
                files: vec![],
            },
            None,
        );
        assert!(m.validate().is_err());
    }
}
