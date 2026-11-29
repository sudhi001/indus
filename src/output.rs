//! Rendering JSON results as tables, Markdown or JSON.

use std::fmt::Write as _;
use std::io::IsTerminal as _;

use clap::ValueEnum;
use comfy_table::{ContentArrangement, Table, presets};
use serde_json::{Map, Value};

/// Sets the default `--output` when the flag is not given.
pub const DEFAULT_OUTPUT_ENV: &str = "INDUS_DEFAULT_OUTPUT";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Markdown,
}

impl OutputFormat {
    /// Flag, then `$INDUS_DEFAULT_OUTPUT`, then `table` on a terminal and `json` otherwise.
    pub fn resolve(flag: Option<Self>) -> Self {
        flag.or_else(|| {
            std::env::var(DEFAULT_OUTPUT_ENV)
                .ok()
                .and_then(|v| Self::from_str(v.trim(), true).ok())
        })
        .unwrap_or_else(|| {
            if std::io::stdout().is_terminal() {
                Self::Table
            } else {
                Self::Json
            }
        })
    }
}

/// How compact JSON output is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonStyle {
    Compact,
    Pretty,
}

/// Renders `value` in `format`. The result has no trailing newline.
pub fn render(value: &Value, format: OutputFormat, style: JsonStyle) -> String {
    match format {
        OutputFormat::Json => match style {
            JsonStyle::Compact => value.to_string(),
            JsonStyle::Pretty => {
                serde_json::to_string_pretty(value).expect("serializing a Value cannot fail")
            }
        },
        OutputFormat::Table => match Grid::from_value(value) {
            Some(grid) => grid.to_table(),
            None => cell(value),
        },
        OutputFormat::Markdown => match Grid::from_value(value) {
            Some(grid) => grid.to_markdown(),
            None => cell(value),
        },
    }
}

/// A header row plus data rows, derived from a JSON value.
struct Grid {
    header: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Grid {
    /// Arrays of objects become one row per object; objects become key/value rows;
    /// arrays of scalars become a single column. Scalars have no grid.
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_object) => {
                let objects: Vec<&Map<String, Value>> =
                    items.iter().filter_map(Value::as_object).collect();
                let mut header: Vec<String> = Vec::new();
                for key in objects.iter().flat_map(|obj| obj.keys()) {
                    if !header.contains(key) {
                        header.push(key.clone());
                    }
                }
                let rows = objects
                    .iter()
                    .map(|obj| {
                        header
                            .iter()
                            .map(|k| obj.get(k).map(cell).unwrap_or_default())
                            .collect()
                    })
                    .collect();
                Some(Self { header, rows })
            }
            Value::Array(items) => Some(Self {
                header: vec!["value".to_owned()],
                rows: items.iter().map(|v| vec![cell(v)]).collect(),
            }),
            Value::Object(obj) => Some(Self {
                header: vec!["field".to_owned(), "value".to_owned()],
                rows: obj.iter().map(|(k, v)| vec![k.clone(), cell(v)]).collect(),
            }),
            _ => None,
        }
    }

    fn to_table(&self) -> String {
        let mut table = Table::new();
        table
            .load_preset(presets::UTF8_FULL_CONDENSED)
            .set_content_arrangement(ContentArrangement::Dynamic)
            .set_header(&self.header);
        for row in &self.rows {
            table.add_row(row);
        }
        table.to_string()
    }

    fn to_markdown(&self) -> String {
        let escape = |s: &str| s.replace('|', "\\|").replace('\n', "<br>");
        let mut out = String::new();
        let header: Vec<String> = self.header.iter().map(|h| escape(h)).collect();
        let _ = writeln!(out, "| {} |", header.join(" | "));
        let _ = write!(out, "|{}", " --- |".repeat(self.header.len()));
        for row in &self.rows {
            let cells: Vec<String> = row.iter().map(|c| escape(c)).collect();
            let _ = write!(out, "\n| {} |", cells.join(" | "));
        }
        out
    }
}

/// One cell: strings unquoted, null empty, nested values as compact JSON.
fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn array_of_objects_unions_columns_in_first_seen_order() {
        let value = json!([{ "a": 1, "b": "x" }, { "c": true, "a": 2 }]);
        let md = render(&value, OutputFormat::Markdown, JsonStyle::Compact);
        assert_eq!(
            md,
            "| a | b | c |\n| --- | --- | --- |\n| 1 | x |  |\n| 2 |  | true |"
        );
    }

    #[test]
    fn object_renders_as_field_value_rows_with_nested_json() {
        let value = json!({ "name": "App", "tags": ["a", "b"], "gone": null });
        let md = render(&value, OutputFormat::Markdown, JsonStyle::Compact);
        assert_eq!(
            md,
            "| field | value |\n| --- | --- |\n| name | App |\n| tags | [\"a\",\"b\"] |\n| gone |  |"
        );
    }

    #[test]
    fn markdown_escapes_pipes_and_newlines() {
        let value = json!({ "notes": "a|b\nc" });
        let md = render(&value, OutputFormat::Markdown, JsonStyle::Compact);
        assert!(md.ends_with("| notes | a\\|b<br>c |"), "got {md:?}");
    }

    #[test]
    fn scalars_render_bare() {
        assert_eq!(
            render(&json!("ok"), OutputFormat::Table, JsonStyle::Compact),
            "ok"
        );
        assert_eq!(
            render(&json!("ok"), OutputFormat::Json, JsonStyle::Compact),
            "\"ok\""
        );
    }

    #[test]
    fn table_contains_headers_and_values() {
        let value = json!([{ "versionName": "1.2.0", "versionCode": 12 }]);
        let table = render(&value, OutputFormat::Table, JsonStyle::Compact);
        for needle in ["versionName", "versionCode", "1.2.0", "12"] {
            assert!(table.contains(needle), "missing {needle:?} in\n{table}");
        }
    }
}
