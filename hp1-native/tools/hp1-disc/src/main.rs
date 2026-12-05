//! CLI de `hp1-disc`.

use clap::{Parser, Subcommand, ValueEnum};
use hp1_disc::analyze::{Analysis, AnalyzeOptions};
use hp1_disc::dat_dir::PotterDir;
use hp1_disc::error::{Error, Result};
use hp1_disc::extract::{extract, ExtractOptions};
use hp1_disc::util::fmt_bytes;
use std::path::PathBuf;
use std::process::ExitCode;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "hp1-disc",
    version,
    about = "Identifica y extrae copias de Harry Potter PS1 (PBP/BIN/CUE)",
    long_about = None
)]
struct Cli {
    /// Aumenta el nivel de log (una o dos veces).
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Identifica la copia y muestra el manifiesto resumido.
    Identify {
        input: PathBuf,
        /// Emite el manifiesto JSON completo.
        #[arg(long)]
        json: bool,
        /// No calcula el SHA-256 de la fuente (más rápido).
        #[arg(long)]
        no_hash: bool,
        /// Calcula hashes de archivos grandes (DAT, vídeos, dummy).
        #[arg(long)]
        hash_large: bool,
    },
    /// Extrae archivos del ISO y/o miembros del archivo POTTER.
    Extract {
        input: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value = "files")]
        what: What,
        /// Omite (en vez de fallar) los datos ausentes en una imagen incompleta.
        #[arg(long)]
        partial: bool,
        /// Ruta del manifiesto (por defecto <out>/manifest.json).
        #[arg(long)]
        manifest: Option<PathBuf>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        no_hash: bool,
        #[arg(long)]
        hash_large: bool,
        #[arg(long)]
        hash_members: bool,
    },
    /// Genera el manifiesto sin extraer.
    Manifest {
        input: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        no_hash: bool,
        #[arg(long)]
        hash_large: bool,
        #[arg(long)]
        hash_members: bool,
    },
    /// Inspecciona un par POTTER.DIR/POTTER.DAT ya extraído.
    InspectDir {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        dat: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Verifica identificación, hashes y completitud (exit 2 si incompleto).
    Verify {
        input: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        hash_large: bool,
    },
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum What {
    Files,
    Archive,
    Bin,
    All,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_tracing(cli.verbose);
    match run(cli.command) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

fn init_tracing(verbose: u8) {
    let default = match verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .try_init();
}

fn options(no_hash: bool, hash_large: bool, hash_members: bool) -> AnalyzeOptions {
    AnalyzeOptions {
        hash_source: !no_hash,
        hash_large,
        hash_members,
    }
}

fn run(command: Command) -> Result<ExitCode> {
    match command {
        Command::Identify {
            input,
            json,
            no_hash,
            hash_large,
        } => {
            let opts = options(no_hash, hash_large, false);
            let analysis = Analysis::build(&input, &opts)?;
            if json {
                print!("{}", analysis.manifest.to_json_pretty()?);
            } else {
                analysis.print_summary();
            }
            Ok(ExitCode::SUCCESS)
        }

        Command::Extract {
            input,
            out,
            what,
            partial,
            manifest,
            json,
            no_hash,
            hash_large,
            hash_members,
        } => {
            let opts = options(no_hash, hash_large, hash_members);
            let mut analysis = Analysis::build(&input, &opts)?;
            let (files, archive, bin) = match what {
                What::Files => (true, false, false),
                What::Archive => (false, true, false),
                What::Bin => (false, false, true),
                What::All => (true, true, false),
            };
            let report = extract(
                &mut analysis,
                &out,
                &ExtractOptions {
                    files,
                    archive,
                    bin,
                    partial,
                },
            )?;
            let manifest_path = manifest.unwrap_or_else(|| out.join("manifest.json"));
            if let Some(parent) = manifest_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&manifest_path, analysis.manifest.to_json_pretty()?)
                .map_err(|e| Error::io_path(&manifest_path, e))?;

            if json {
                print!("{}", analysis.manifest.to_json_pretty()?);
            } else {
                println!(
                    "Extraídos {} archivos ({}), omitidos {}.",
                    report.written.len(),
                    fmt_bytes(report.bytes),
                    report.skipped.len()
                );
                for s in &report.skipped {
                    println!("  omitido: {s}");
                }
                println!("Manifiesto: {}", manifest_path.display());
                for w in &analysis.manifest.warnings {
                    println!("Aviso: {w}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Command::Manifest {
            input,
            out,
            no_hash,
            hash_large,
            hash_members,
        } => {
            let opts = options(no_hash, hash_large, hash_members);
            let analysis = Analysis::build(&input, &opts)?;
            let json = analysis.manifest.to_json_pretty()?;
            match out {
                Some(path) => {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&path, json).map_err(|e| Error::io_path(&path, e))?;
                    println!("Manifiesto: {}", path.display());
                }
                None => print!("{json}"),
            }
            Ok(ExitCode::SUCCESS)
        }

        Command::InspectDir { dir, dat, json } => {
            let parsed = PotterDir::parse_file(&dir)?;
            let dat_len = std::fs::metadata(&dat)
                .map_err(|e| Error::io_path(&dat, e))?
                .len();
            if dat_len > u32::MAX as u64 {
                return Err(Error::range("POTTER.DAT demasiado grande"));
            }
            let v = parsed.validate(dat_len as u32);
            if json {
                let members: Vec<_> = parsed
                    .entries
                    .iter()
                    .map(|e| {
                        serde_json::json!({
                            "name": e.name,
                            "offset": e.offset,
                            "size": e.size,
                            "available": e.end() <= dat_len,
                        })
                    })
                    .collect();
                let out = serde_json::json!({
                    "dir_file": dir.file_name().map(|s| s.to_string_lossy().to_string()),
                    "dat_size": dat_len,
                    "entry_count": parsed.entry_count(),
                    "total_size": v.total_size,
                    "max_end": v.max_end,
                    "out_of_range": v.out_of_range,
                    "overlaps": v.overlaps,
                    "duplicates": v.duplicates,
                    "members": members,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            } else {
                println!("Entradas:    {}", parsed.entry_count());
                println!("DAT:         {} bytes", dat_len);
                println!("Suma:        {} bytes", v.total_size);
                println!("Fin máximo:  {} (0x{:x})", v.max_end, v.max_end);
                println!("Fuera rango: {}", v.out_of_range.len());
                println!("Solapes:     {}", v.overlaps.len());
                println!("Duplicados:  {}", v.duplicates.len());
                for x in &v.out_of_range {
                    println!("  {x}");
                }
                for x in &v.overlaps {
                    println!("  {x}");
                }
                for x in &v.duplicates {
                    println!("  duplicado: {x}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }

        Command::Verify {
            input,
            json,
            hash_large,
        } => {
            let opts = options(false, hash_large, false);
            let analysis = Analysis::build(&input, &opts)?;
            let m = &analysis.manifest;
            let mut ok = true;

            if json {
                print!("{}", m.to_json_pretty()?);
            } else {
                println!("[ok] fuente: {}", m.source.file_name);
                println!(
                    "[ok] ISO9660: volumen {} con {} sectores declarados",
                    m.disc.volume_id, m.disc.volume_space_sectors
                );
                println!(
                    "[{}] completitud: {} de {} sectores",
                    if m.disc.complete { "ok" } else { "!!" },
                    m.disc.observed_sectors,
                    m.disc.volume_space_sectors
                );
                if let Some(a) = &m.archive {
                    println!(
                        "[ok] POTTER.DIR: {} entradas; DAT {}",
                        a.entry_count,
                        fmt_bytes(a.dat_size as u64)
                    );
                    let missing = a.members.iter().filter(|x| !x.available).count();
                    println!(
                        "[{}] miembros disponibles: {} de {}",
                        if missing == 0 { "ok" } else { "!!" },
                        a.members.len() - missing,
                        a.members.len()
                    );
                } else {
                    println!("[!!] no hay archivo POTTER.DIR/DAT válido");
                }
                if !m.errors.is_empty() {
                    println!("[!!] errores: {}", m.errors.len());
                }
                for w in &m.warnings {
                    println!("[aviso] {w}");
                }
            }

            if !m.disc.complete || !m.errors.is_empty() {
                ok = false;
            }
            match &m.archive {
                Some(a) => {
                    if a.members.iter().any(|x| !x.available) {
                        ok = false;
                    }
                }
                None => ok = false,
            }
            Ok(if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            })
        }
    }
}
