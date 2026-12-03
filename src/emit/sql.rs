//! Deterministic SQLite / Cloudflare D1 DDL emitter (`sql/schema.sql`).

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::emit::{sql_banner, to_snake_case, EmitContext};
use crate::ir::{Field, FieldType, IntRange, LenRange, RecordDef, ScalarType, Schema, TypeDef};

pub fn emit(schema: &Schema, ctx: &EmitContext<'_>) -> String {
    let mut out = sql_banner(ctx);
    let enums: HashMap<&str, &[String]> = schema
        .types
        .iter()
        .filter_map(|t| match t {
            TypeDef::Enum(e) => Some((e.name.as_str(), e.variants.as_slice())),
            _ => None,
        })
        .collect();

    let tables: Vec<&RecordDef> = schema
        .types
        .iter()
        .filter_map(|t| match t {
            TypeDef::Record(r) if r.table.is_some() => Some(r),
            _ => None,
        })
        .collect();

    if tables.is_empty() {
        out.push_str("-- No @table(\"...\") records declared in this schema.\n");
        return out;
    }

    for (idx, rec) in tables.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        emit_table(&mut out, rec, &enums);
    }
    out
}

fn emit_table(out: &mut String, rec: &RecordDef, enums: &HashMap<&str, &[String]>) {
    let table = rec.table.as_deref().unwrap_or("unknown");
    let _ = writeln!(out, "CREATE TABLE IF NOT EXISTS {table} (");

    let mut cols: Vec<String> = Vec::with_capacity(rec.fields.len());
    for f in &rec.fields {
        cols.push(format!("  {}", emit_column(f, enums)));
    }
    out.push_str(&cols.join(",\n"));
    out.push_str("\n);\n");
}

fn emit_column(f: &Field, enums: &HashMap<&str, &[String]>) -> String {
    let col = to_snake_case(&f.name);
    let (sql_ty, checks) = column_type_and_checks(&col, &f.ty, enums);

    let mut parts = vec![col.clone(), sql_ty.to_string()];
    if !f.optional {
        parts.push("NOT NULL".to_string());
    }
    if !checks.is_empty() {
        let joined = checks.join(" AND ");
        if f.optional {
            parts.push(format!("CHECK ({col} IS NULL OR ({joined}))"));
        } else {
            parts.push(format!("CHECK ({joined})"));
        }
    }
    parts.join(" ")
}

fn column_type_and_checks(
    col: &str,
    ty: &FieldType,
    enums: &HashMap<&str, &[String]>,
) -> (&'static str, Vec<String>) {
    match ty {
        FieldType::Scalar(ScalarType::String(r)) => ("TEXT", len_checks(col, *r)),
        FieldType::Scalar(ScalarType::Email(r)) => {
            let mut c = len_checks(col, *r);
            c.push(format!("instr({col}, '@') > 1"));
            ("TEXT", c)
        }
        FieldType::Scalar(ScalarType::Iso8601) => ("TEXT", vec![format!("length({col}) >= 10")]),
        FieldType::Scalar(ScalarType::Int(IntRange { min, max })) => {
            let mut c = Vec::new();
            if let Some(lo) = min {
                c.push(format!("{col} >= {lo}"));
            }
            if let Some(hi) = max {
                c.push(format!("{col} <= {hi}"));
            }
            ("INTEGER", c)
        }
        FieldType::Scalar(ScalarType::Bool) => ("INTEGER", vec![format!("{col} IN (0, 1)")]),
        FieldType::Named(name) => {
            if let Some(variants) = enums.get(name.as_str()) {
                let list: Vec<String> = variants.iter().map(|v| format!("'{v}'")).collect();
                ("TEXT", vec![format!("{col} IN ({})", list.join(", "))])
            } else {
                ("TEXT", vec![format!("json_valid({col})")])
            }
        }
        FieldType::List(_) => ("TEXT", vec![format!("json_valid({col})")]),
    }
}

fn len_checks(col: &str, r: LenRange) -> Vec<String> {
    let mut c = Vec::new();
    if let Some(lo) = r.min {
        c.push(format!("length({col}) >= {lo}"));
    }
    if let Some(hi) = r.max {
        c.push(format!("length({col}) <= {hi}"));
    }
    c
}
