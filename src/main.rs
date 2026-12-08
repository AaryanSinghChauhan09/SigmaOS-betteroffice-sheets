#![forbid(unsafe_code)]
//! SigmaOS-betteroffice-sheets — spreadsheet CLI.
//!
//! Commands:
//!   load <file.csv> [name]        import CSV into sheet model
//!   save [file.csv]                export sheet to CSV
//!   set <cell> <value>             set A1 cell (number or text)
//!   get <cell>                     print cell value
//!   sum <col> <r0> <r1>            sum numeric column range (0-based rows)
//!   stats <col> <r0> <r1>          count/sum/min/max/mean for column
//!   info                           sheet summary
//! Sheet persists as CSV at --store (default ./sheet.csv).

use betteroffice_sheets::{CellValue, Sheet};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn out(s: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{s}");
}

fn store_path(args: &[String]) -> PathBuf {
    if let Some(i) = args.iter().position(|a| a == "--store") {
        if let Some(p) = args.get(i + 1) {
            return PathBuf::from(p);
        }
    }
    if let Ok(p) = std::env::var("SIGMAOS_BETTEROFFICE_SHEETS_STORE") {
        return PathBuf::from(p);
    }
    PathBuf::from("sheet.csv")
}

fn load_sheet(path: &PathBuf) -> Sheet {
    match std::fs::read_to_string(path) {
        Ok(text) => Sheet::from_csv(&text, "sheet").unwrap_or_else(|_| Sheet::new("sheet")),
        Err(_) => Sheet::new("sheet"),
    }
}

fn save_sheet(sheet: &Sheet, path: &PathBuf) -> Result<(), String> {
    std::fs::write(path, sheet.to_csv()).map_err(|e| e.to_string())
}

/// Parse A1 notation (e.g. "B3") to (row, col), 0-based. Also accepts "r,c".
fn a1(cell: &str) -> Option<(u32, u32)> {
    if let Some((r, c)) = cell.split_once(',') {
        return Some((r.parse().ok()?, c.parse().ok()?));
    }
    let bytes = cell.as_bytes();
    let mut col = 0u32;
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
        col = col * 26 + (bytes[i].to_ascii_uppercase() - b'A') as u32 + 1;
        i += 1;
    }
    if i == 0 || i == bytes.len() {
        return None;
    }
    let row: u32 = cell[i..].parse().ok()?;
    if row == 0 {
        return None;
    }
    Some((row - 1, col - 1))
}

fn col_index(col: &str) -> Option<u32> {
    // "A".."Z" or number
    if let Ok(n) = col.parse::<u32>() {
        return Some(n);
    }
    let mut v = 0u32;
    for b in col.bytes() {
        if !b.is_ascii_alphabetic() {
            return None;
        }
        v = v * 26 + (b.to_ascii_uppercase() - b'A') as u32 + 1;
    }
    Some(v - 1)
}

fn positional(args: &[String]) -> Vec<String> {
    let mut pos = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--store" {
            it.next();
            continue;
        }
        if !a.starts_with('-') {
            pos.push(a.clone());
        }
    }
    pos
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pos = positional(&args);
    if pos.is_empty() {
        eprintln!("usage: betteroffice-sheets load|save|set|get|sum|stats|info ...");
        return ExitCode::from(2);
    }
    let path = store_path(&args);
    match pos[0].as_str() {
        "load" => {
            if pos.len() < 2 {
                eprintln!("usage: betteroffice-sheets load <file.csv> [name]");
                return ExitCode::from(2);
            }
            let text = match std::fs::read_to_string(&pos[1]) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let name = pos.get(2).cloned().unwrap_or_else(|| "sheet".into());
            let sheet = match Sheet::from_csv(&text, &name) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("parse error: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match save_sheet(&sheet, &path) {
                Ok(()) => {
                    out(&format!(
                        "loaded {} cells -> {}",
                        sheet.used_cells(),
                        path.display()
                    ));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "save" => {
            let sheet = load_sheet(&path);
            let dest = pos
                .get(1)
                .map(PathBuf::from)
                .unwrap_or_else(|| path.clone());
            match save_sheet(&sheet, &dest) {
                Ok(()) => {
                    out(&format!(
                        "saved {} -> {}",
                        sheet.used_cells(),
                        dest.display()
                    ));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "set" => {
            if pos.len() < 3 {
                eprintln!("usage: betteroffice-sheets set <cell> <value>");
                return ExitCode::from(2);
            }
            let Some((r, c)) = a1(&pos[1]) else {
                eprintln!("bad cell: {}", pos[1]);
                return ExitCode::from(2);
            };
            let mut sheet = load_sheet(&path);
            let v = if let Ok(n) = pos[2].parse::<f64>() {
                CellValue::Number(n)
            } else {
                CellValue::Text(pos[2].clone())
            };
            sheet.set(r, c, v);
            match save_sheet(&sheet, &path) {
                Ok(()) => {
                    out("set");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "get" => {
            if pos.len() < 2 {
                eprintln!("usage: betteroffice-sheets get <cell>");
                return ExitCode::from(2);
            }
            let Some((r, c)) = a1(&pos[1]) else {
                eprintln!("bad cell: {}", pos[1]);
                return ExitCode::from(2);
            };
            let sheet = load_sheet(&path);
            match sheet.get(r, c) {
                CellValue::Empty => out(""),
                CellValue::Number(n) => out(&format!("{n}")),
                CellValue::Text(t) => out(t),
                CellValue::Formula(f) => out(&format!("={f}")),
            }
            ExitCode::SUCCESS
        }
        "sum" | "stats" => {
            if pos.len() < 4 {
                eprintln!("usage: betteroffice-sheets {0} <col> <r0> <r1>", pos[0]);
                return ExitCode::from(2);
            }
            let Some(c) = col_index(&pos[1]) else {
                eprintln!("bad col: {}", pos[1]);
                return ExitCode::from(2);
            };
            let (r0, r1): (u32, u32) = match (pos[2].parse(), pos[3].parse()) {
                (Ok(a), Ok(b)) => (a, b),
                _ => {
                    eprintln!("bad row range");
                    return ExitCode::from(2);
                }
            };
            let sheet = load_sheet(&path);
            let stats = sheet.column_stats(c, r0..r1 + 1);
            if pos[0] == "sum" {
                out(&format!("{}", stats.sum));
            } else {
                out(&format!(
                    "count={} sum={} min={:?} max={:?} mean={:?}",
                    stats.count, stats.sum, stats.min, stats.max, stats.mean
                ));
            }
            ExitCode::SUCCESS
        }
        "info" => {
            let sheet = load_sheet(&path);
            out(&format!(
                "name={} cells={} store={}",
                sheet.name,
                sheet.used_cells(),
                path.display()
            ));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unknown command: {}", pos[0]);
            ExitCode::from(2)
        }
    }
}
