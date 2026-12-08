#![forbid(unsafe_code)]
/// BetterOffice Sheets: sparse cell grid with formula evaluation stubs.
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum CellValue {
    Empty,
    Number(f64),
    Text(String),
    Formula(String),
}

#[derive(Debug, Default)]
pub struct Sheet {
    cells: HashMap<(u32, u32), CellValue>,
    pub name: String,
}

impl Sheet {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            cells: HashMap::new(),
        }
    }

    pub fn set(&mut self, row: u32, col: u32, v: CellValue) {
        self.cells.insert((row, col), v);
    }

    pub fn get(&self, row: u32, col: u32) -> &CellValue {
        self.cells.get(&(row, col)).unwrap_or(&CellValue::Empty)
    }

    pub fn sum_column(&self, col: u32, rows: std::ops::Range<u32>) -> f64 {
        rows.filter_map(|r| {
            if let CellValue::Number(n) = self.get(r, col) {
                Some(*n)
            } else {
                None
            }
        })
        .sum()
    }

    pub fn used_cells(&self) -> usize {
        self.cells.len()
    }
}

impl Sheet {
    /// Iterate all non-empty cells as (row, col, &CellValue).
    pub fn cells(&self) -> impl Iterator<Item = (u32, u32, &CellValue)> {
        // BTreeMap would be ordered; HashMap is not — sort by collecting.
        let mut v: Vec<_> = self.cells.iter().collect();
        v.sort_by_key(|((r, c), _)| (*r, *c));
        v.into_iter()
            .map(|((r, c), val)| (*r, *c, val))
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// Parse CSV text into the sheet. First row is row 0; cells that
    /// parse as f64 become Number, everything else Text, empty -> Empty.
    /// Quoted fields with `""` escapes are supported.
    pub fn from_csv(text: &str, name: &str) -> Result<Self, String> {
        let mut sheet = Self::new(name);
        for (r, row) in parse_csv_rows(text).iter().enumerate() {
            for (c, field) in row.iter().enumerate() {
                let v = if field.is_empty() {
                    CellValue::Empty
                } else if let Ok(n) = field.trim().parse::<f64>() {
                    CellValue::Number(n)
                } else {
                    CellValue::Text(field.clone())
                };
                sheet.set(r as u32, c as u32, v);
            }
        }
        Ok(sheet)
    }

    /// Serialize the used range as CSV (rectangular, Empty -> "").
    pub fn to_csv(&self) -> String {
        let mut max_r = 0u32;
        let mut max_c = 0u32;
        for (r, c) in self.cells.keys() {
            max_r = max_r.max(*r);
            max_c = max_c.max(*c);
        }
        let mut out = String::new();
        for r in 0..=max_r {
            for c in 0..=max_c {
                if c > 0 {
                    out.push(',');
                }
                if let CellValue::Text(t) = self.get(r, c) {
                    if t.contains(',') || t.contains('"') || t.contains('\n') {
                        out.push('"');
                        out.push_str(&t.replace('"', "\"\""));
                        out.push('"');
                    } else {
                        out.push_str(t);
                    }
                } else if let CellValue::Number(n) = self.get(r, c) {
                    out.push_str(&format!("{n}"));
                } else if let CellValue::Formula(f) = self.get(r, c) {
                    out.push('=');
                    out.push_str(f);
                }
            }
            out.push('\n');
        }
        out
    }

    /// Column statistics for numeric cells in `col` over rows `range`.
    pub fn column_stats(&self, col: u32, rows: std::ops::Range<u32>) -> ColumnStats {
        let mut stats = ColumnStats::default();
        for r in rows {
            if let CellValue::Number(n) = self.get(r, col) {
                stats.count += 1;
                stats.sum += *n;
                stats.min = Some(stats.min.map_or(*n, |m: f64| m.min(*n)));
                stats.max = Some(stats.max.map_or(*n, |m: f64| m.max(*n)));
            }
        }
        stats.mean = if stats.count > 0 {
            Some(stats.sum / stats.count as f64)
        } else {
            None
        };
        stats
    }
}

/// Summary statistics over a numeric column range.
#[derive(Debug, Clone, Default)]
pub struct ColumnStats {
    /// Count of numeric cells.
    pub count: u64,
    /// Sum of values.
    pub sum: f64,
    /// Minimum value.
    pub min: Option<f64>,
    /// Maximum value.
    pub max: Option<f64>,
    /// Mean value.
    pub mean: Option<f64>,
}

/// RFC-4180-ish CSV row parser (quoted fields, `""` escapes, CRLF/LF).
pub fn parse_csv_rows(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => row.push(std::mem::take(&mut field)),
            '\n' if !in_quotes => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\r' if !in_quotes => {}
            _ => field.push(c),
        }
    }
    if in_quotes {
        // unterminated quote: treat rest as literal
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_and_get_number_aaa() {
        let mut s = Sheet::new("Sheet1");
        s.set(0, 0, CellValue::Number(42.0));
        if let CellValue::Number(n) = s.get(0, 0) {
            assert_eq!(*n, 42.0);
        } else {
            panic!("wrong type");
        }
    }

    #[test]
    fn test_empty_cell_returns_empty_aaa() {
        let s = Sheet::new("Sheet1");
        assert!(matches!(s.get(99, 99), CellValue::Empty));
    }

    #[test]
    fn test_sum_column_aaa() {
        let mut s = Sheet::new("Sheet1");
        s.set(0, 0, CellValue::Number(10.0));
        s.set(1, 0, CellValue::Number(20.0));
        s.set(2, 0, CellValue::Number(30.0));
        assert_eq!(s.sum_column(0, 0..3), 60.0);
    }

    #[test]
    fn test_used_cells_count_aaa() {
        let mut s = Sheet::new("Sheet1");
        s.set(0, 0, CellValue::Text("hello".into()));
        s.set(1, 1, CellValue::Number(1.0));
        assert_eq!(s.used_cells(), 2);
    }
}
