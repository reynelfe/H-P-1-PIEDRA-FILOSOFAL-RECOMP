//! CLI de `hp1-asl`: desensambla bytecode ASL y resume tablas de opcodes.

use clap::{Parser, Subcommand};
use hp1_asl::decoder::read_words;
use hp1_asl::disasm::{disassemble, scan_start};
use hp1_asl::error::{Error, Result};
use hp1_asl::table::OpcodeTable;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use tracing_subscriber::EnvFilter;

const MAX_BYTECODE: u64 = 64 << 20;

#[derive(Parser)]
#[command(
    name = "hp1-asl",
    version,
    about = "Desensamblador y VM de referencia para scripts ASL de HP1 PS1"
)]
struct Cli {
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    verbose: u8,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Desensambla un archivo de palabras de 32 bits little-endian.
    Disasm {
        file: PathBuf,
        /// Tabla TSV de opcodes (opcode, extra_words, handler_address, name…).
        #[arg(long)]
        table: PathBuf,
        /// Dirección base para mostrar (hex o decimal).
        #[arg(long, default_value = "0")]
        base: String,
        #[arg(long)]
        json: bool,
        /// Palabra inicial (para saltar cabeceras conocidas).
        #[arg(long, default_value_t = 0, conflicts_with = "scan")]
        start_word: usize,
        /// Busca automáticamente el inicio de código tras la cabecera.
        #[arg(long)]
        scan: bool,
        /// Máximo de instrucciones (0 = sin límite).
        #[arg(long, default_value_t = 0)]
        max: usize,
        /// Falla (exit 2) si aparece un opcode desconocido.
        #[arg(long)]
        strict: bool,
    },
    /// Resume una tabla de opcodes.
    Table {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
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

fn run(command: Command) -> Result<ExitCode> {
    match command {
        Command::Disasm {
            file,
            table,
            base,
            json,
            start_word,
            scan,
            max,
            strict,
        } => {
            let base = parse_u32(&base, "base")?;
            let table = load_table(&table)?;
            let words = load_words(&file)?;

            let start_word = if scan {
                let found = scan_start(&words, &table, 64, 8).ok_or_else(|| {
                    Error::Format(
                        "no se encontró un inicio de código plausible tras la cabecera".to_string(),
                    )
                })?;
                let line = format!(
                    "scan: best_start_word={} known={} unknown={} reached_end={}",
                    found.start_word, found.known, found.unknown, found.reached_end
                );
                if json {
                    eprintln!("{line}");
                } else {
                    println!("{line}");
                }
                found.start_word
            } else {
                start_word
            };
            if start_word > words.len() {
                return Err(Error::Format(format!(
                    "start-word {start_word} excede {} palabras",
                    words.len()
                )));
            }
            let slice = &words[start_word..];
            let base = base.wrapping_add((start_word as u32).wrapping_mul(4));
            let lines = disassemble(slice, &table, base, max)?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&lines)
                        .map_err(|e| Error::Format(format!("JSON: {e}")))?
                );
            } else {
                for line in &lines {
                    let mark = if line.known { ' ' } else { '!' };
                    let extra = if line.extra.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " extra=[{}]",
                            line.extra
                                .iter()
                                .map(|w| format!("0x{w:08X}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    };
                    println!(
                        "{mark} 0x{:08X}  {:08X}  {:<28} imm={:<6} size={}{extra}",
                        line.address, line.word, line.name, line.imm, line.size_words
                    );
                }
            }
            let unknown: Vec<_> = lines.iter().filter(|l| !l.known).collect();
            if strict && !unknown.is_empty() {
                let first = unknown[0];
                eprintln!(
                    "error: {} opcodes desconocidos; primero 0x{:04X} en 0x{:08X}",
                    unknown.len(),
                    first.opcode,
                    first.address
                );
                return Ok(ExitCode::from(2));
            }
            Ok(ExitCode::SUCCESS)
        }

        Command::Table { file, json } => {
            let table = load_table(&file)?;
            let mut statuses: BTreeMap<String, usize> = BTreeMap::new();
            let mut confidence: BTreeMap<String, usize> = BTreeMap::new();
            let mut extra: BTreeMap<u8, usize> = BTreeMap::new();
            let mut with_handler = 0usize;
            for spec in table.iter() {
                *statuses.entry(spec.status.clone()).or_default() += 1;
                *confidence.entry(spec.confidence.clone()).or_default() += 1;
                *extra.entry(spec.extra_words).or_default() += 1;
                if spec.handler_address.is_some() {
                    with_handler += 1;
                }
            }
            if json {
                let out = serde_json::json!({
                    "opcodes": table.len(),
                    "with_handler": with_handler,
                    "status": statuses,
                    "confidence": confidence,
                    "extra_words": extra,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&out)
                        .map_err(|e| Error::Format(format!("JSON: {e}")))?
                );
            } else {
                println!("opcodes: {}", table.len());
                println!("with_handler: {with_handler}");
                println!("status:");
                for (k, v) in &statuses {
                    println!("  {k}: {v}");
                }
                println!("confidence:");
                for (k, v) in &confidence {
                    println!("  {k}: {v}");
                }
                println!("extra_words:");
                for (k, v) in &extra {
                    println!("  {k}: {v}");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn load_table(path: &Path) -> Result<OpcodeTable> {
    tracing::debug!(path = %path.display(), "leyendo tabla de opcodes");
    let text = std::fs::read_to_string(path).map_err(|e| Error::io_path(path, e))?;
    OpcodeTable::parse_tsv(&text)
}

fn load_words(path: &Path) -> Result<Vec<u32>> {
    let meta = std::fs::metadata(path).map_err(|e| Error::io_path(path, e))?;
    if meta.len() > MAX_BYTECODE {
        return Err(Error::Format(format!(
            "{}: {} bytes excede el límite de {}",
            path.display(),
            meta.len(),
            MAX_BYTECODE
        )));
    }
    let bytes = std::fs::read(path).map_err(|e| Error::io_path(path, e))?;
    read_words(&bytes)
}

fn parse_u32(s: &str, what: &str) -> Result<u32> {
    let s = s.trim();
    let (radix, digits) = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(d) => (16, d),
        None => (10, s),
    };
    u32::from_str_radix(digits, radix).map_err(|_| Error::Format(format!("{what} inválido: {s:?}")))
}
