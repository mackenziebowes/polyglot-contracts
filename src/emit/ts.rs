//! Deterministic TypeScript emitter (`ts/contracts.ts`).

use std::fmt::Write as _;

use crate::emit::{slash_banner, to_camel_case, to_pascal_case, EmitContext};
use crate::ir::{
    EnumDef, Field, FieldType, IntRange, RecordDef, ScalarType, Schema, TypeDef, UnionDef,
};

pub fn emit(schema: &Schema, ctx: &EmitContext<'_>) -> String {
    let mut out = slash_banner(ctx);
    out.push_str(
        r#"export type ParseResult<T> =
  | { ok: true; value: T }
  | { ok: false; code: "invalid"; field: string; message: string };

"#,
    );

    for def in &schema.types {
        match def {
            TypeDef::Enum(e) => emit_enum(&mut out, e),
            TypeDef::Record(r) => emit_record(&mut out, r),
            TypeDef::Union(u) => emit_union(&mut out, u),
        }
    }

    out.push_str(TS_HELPERS);
    out.push('\n');

    for def in &schema.types {
        match def {
            TypeDef::Enum(e) => emit_enum_parser(&mut out, e),
            TypeDef::Record(r) => emit_record_parser(&mut out, r),
            TypeDef::Union(u) => emit_union_parser(&mut out, u),
        }
    }

    out
}

fn ts_type(ty: &FieldType) -> String {
    match ty {
        FieldType::Scalar(ScalarType::String(_))
        | FieldType::Scalar(ScalarType::Email(_))
        | FieldType::Scalar(ScalarType::Iso8601) => "string".to_string(),
        FieldType::Scalar(ScalarType::Int(_)) => "number".to_string(),
        FieldType::Scalar(ScalarType::Bool) => "boolean".to_string(),
        FieldType::List(inner) => format!("{}[]", ts_type(inner)),
        FieldType::Named(name) => name.clone(),
    }
}

fn emit_enum(out: &mut String, e: &EnumDef) {
    let literals: Vec<String> = e.variants.iter().map(|v| format!("{v:?}")).collect();
    let _ = writeln!(out, "export const {}Values = [{}] as const;", e.name, literals.join(", "));
    let _ = writeln!(out, "export type {} = (typeof {}Values)[number];\n", e.name, e.name);
}

fn emit_record(out: &mut String, r: &RecordDef) {
    let _ = writeln!(out, "export interface {} {{", r.name);
    for f in &r.fields {
        let prop = to_camel_case(&f.name);
        let q = if f.optional { "?" } else { "" };
        let _ = writeln!(out, "  {prop}{q}: {};", ts_type(&f.ty));
    }
    let _ = writeln!(out, "}}\n");
}

fn emit_union(out: &mut String, u: &UnionDef) {
    let _ = writeln!(out, "export type {} =", u.name);
    for (idx, v) in u.variants.iter().enumerate() {
        let sep = if idx + 1 == u.variants.len() { ";" } else { "" };
        if v.fields.is_empty() {
            let _ = writeln!(out, "  | {{ tag: {:?} }}{sep}", v.name);
        } else {
            let parts: Vec<String> = v
                .fields
                .iter()
                .map(|f| {
                    let prop = to_camel_case(&f.name);
                    let q = if f.optional { "?" } else { "" };
                    format!("{prop}{q}: {}", ts_type(&f.ty))
                })
                .collect();
            let _ = writeln!(
                out,
                "  | {{ tag: {:?}; {} }}{sep}",
                v.name,
                parts.join("; ")
            );
        }
    }
    out.push('\n');
}

fn emit_enum_parser(out: &mut String, e: &EnumDef) {
    let fn_name = format!("parse{}Value", to_pascal_case(&e.name));
    let _ = writeln!(
        out,
        "function {fn_name}(raw: unknown, field: string, trim: boolean): ParseResult<{}> {{",
        e.name
    );
    let _ = writeln!(
        out,
        "  if (typeof raw !== \"string\") return invalid(field, \"expected string\");"
    );
    let _ = writeln!(out, "  const s = trim ? raw.trim() : raw;");
    let _ = writeln!(
        out,
        "  if (({}Values as readonly string[]).includes(s)) return {{ ok: true, value: s as {} }};",
        e.name, e.name
    );
    let _ = writeln!(
        out,
        "  return invalid(field, `invalid {} value: ${{s}}`);",
        e.name
    );
    let _ = writeln!(out, "}}\n");
}

fn emit_record_parser(out: &mut String, r: &RecordDef) {
    let pub_name = format!("parse{}", to_pascal_case(&r.name));
    let val_name = format!("parse{}Value", to_pascal_case(&r.name));

    let _ = writeln!(
        out,
        "export function {pub_name}(input: unknown): ParseResult<{}> {{",
        r.name
    );
    let _ = writeln!(out, "  return {val_name}(input, \"$\");");
    let _ = writeln!(out, "}}\n");

    let _ = writeln!(
        out,
        "function {val_name}(input: unknown, rootField: string): ParseResult<{}> {{",
        r.name
    );
    let _ = writeln!(
        out,
        "  if (!isPlainObject(input)) return invalid(rootField, \"expected JSON object\");"
    );

    for (idx, f) in r.fields.iter().enumerate() {
        emit_extract_ts_field(out, f, idx);
    }

    let _ = writeln!(out, "  const result: {} = {{", r.name);
    for (idx, f) in r.fields.iter().enumerate() {
        let prop = to_camel_case(&f.name);
        if f.optional {
            let _ = writeln!(out, "    ...(r{idx} !== undefined ? {{ {prop}: r{idx} }} : {{}}),");
        } else {
            let _ = writeln!(out, "    {prop}: r{idx},");
        }
    }
    let _ = writeln!(out, "  }};");
    let _ = writeln!(out, "  return {{ ok: true, value: result }};");
    let _ = writeln!(out, "}}\n");
}

fn emit_union_parser(out: &mut String, u: &UnionDef) {
    let pub_name = format!("parse{}", to_pascal_case(&u.name));
    let val_name = format!("parse{}Value", to_pascal_case(&u.name));

    let _ = writeln!(
        out,
        "export function {pub_name}(input: unknown): ParseResult<{}> {{",
        u.name
    );
    let _ = writeln!(out, "  return {val_name}(input, \"$\");");
    let _ = writeln!(out, "}}\n");

    let _ = writeln!(
        out,
        "function {val_name}(input: unknown, rootField: string): ParseResult<{}> {{",
        u.name
    );
    let _ = writeln!(
        out,
        "  if (!isPlainObject(input)) return invalid(rootField, \"expected JSON object\");"
    );
    let _ = writeln!(
        out,
        "  const tag = input[\"tag\"];\n  if (typeof tag !== \"string\") return invalid(\"tag\", \"missing required union tag\");"
    );
    let _ = writeln!(out, "  switch (tag) {{");
    for v in &u.variants {
        let _ = writeln!(out, "    case {:?}: {{", v.name);
        for (idx, f) in v.fields.iter().enumerate() {
            emit_extract_ts_field_indented(out, f, idx, "      ");
        }
        let _ = writeln!(out, "      return {{");
        let _ = writeln!(out, "        ok: true,");
        let _ = writeln!(out, "        value: {{");
        let _ = writeln!(out, "          tag: {:?},", v.name);
        for (idx, f) in v.fields.iter().enumerate() {
            let prop = to_camel_case(&f.name);
            if f.optional {
                let _ = writeln!(
                    out,
                    "          ...(r{idx} !== undefined ? {{ {prop}: r{idx} }} : {{}}),"
                );
            } else {
                let _ = writeln!(out, "          {prop}: r{idx},");
            }
        }
        let _ = writeln!(out, "        }},");
        let _ = writeln!(out, "      }};");
        let _ = writeln!(out, "    }}");
    }
    let _ = writeln!(
        out,
        "    default: return invalid(\"tag\", `unknown {} variant: ${{tag}}`);",
        u.name
    );
    let _ = writeln!(out, "  }}");
    let _ = writeln!(out, "}}\n");
}

fn emit_extract_ts_field(out: &mut String, f: &Field, idx: usize) {
    emit_extract_ts_field_indented(out, f, idx, "  ");
}

fn emit_extract_ts_field_indented(out: &mut String, f: &Field, idx: usize, indent: &str) {
    let mut keys: Vec<String> = Vec::with_capacity(1 + f.attrs.aliases.len());
    keys.push(format!("{:?}", f.wire_key()));
    for a in &f.attrs.aliases {
        keys.push(format!("{:?}", a));
    }
    let keys_arr = format!("[{}]", keys.join(", "));
    let wire_label = f.wire_key();

    let parser_call = emit_ts_value_call(&f.ty, f.attrs.trim, wire_label, &format!("raw{idx}"));
    let _ = writeln!(out, "{indent}const raw{idx} = findField(input, {keys_arr});");
    if f.optional {
        let _ = writeln!(
            out,
            "{indent}let r{idx}: {} | undefined = undefined;",
            ts_type(&f.ty)
        );
        let _ = writeln!(out, "{indent}if (raw{idx} !== undefined && raw{idx} !== null) {{");
        let _ = writeln!(out, "{indent}  const res{idx} = {parser_call};");
        let _ = writeln!(out, "{indent}  if (!res{idx}.ok) return res{idx};");
        let _ = writeln!(out, "{indent}  r{idx} = res{idx}.value;");
        let _ = writeln!(out, "{indent}}}");
    } else {
        let _ = writeln!(
            out,
            "{indent}if (raw{idx} === undefined || raw{idx} === null) return invalid({wire_label:?}, \"missing required field\");"
        );
        let _ = writeln!(out, "{indent}const res{idx} = {parser_call};");
        let _ = writeln!(out, "{indent}if (!res{idx}.ok) return res{idx};");
        let _ = writeln!(out, "{indent}const r{idx} = res{idx}.value;");
    }
}

fn emit_ts_value_call(ty: &FieldType, trim: bool, field_label: &str, expr: &str) -> String {
    match ty {
        FieldType::Scalar(ScalarType::String(r)) => {
            let min = opt_usize_ts(r.min);
            let max = opt_usize_ts(r.max);
            format!("parseStringVal({expr}, {field_label:?}, {trim}, {min}, {max})")
        }
        FieldType::Scalar(ScalarType::Email(r)) => {
            let min = opt_usize_ts(r.min);
            let max = opt_usize_ts(r.max);
            format!("parseEmailVal({expr}, {field_label:?}, {trim}, {min}, {max})")
        }
        FieldType::Scalar(ScalarType::Iso8601) => {
            format!("parseIso8601Val({expr}, {field_label:?}, {trim})")
        }
        FieldType::Scalar(ScalarType::Int(IntRange { min, max })) => {
            let lo = opt_i64_ts(*min);
            let hi = opt_i64_ts(*max);
            format!("parseIntVal({expr}, {field_label:?}, {lo}, {hi})")
        }
        FieldType::Scalar(ScalarType::Bool) => {
            format!("parseBoolVal({expr}, {field_label:?})")
        }
        FieldType::Named(name) => {
            let fn_name = format!("parse{}Value", to_pascal_case(name));
            format!("{fn_name}({expr}, {field_label:?}, {trim})")
        }
        FieldType::List(inner) => {
            let inner_fn = format!(
                "(item) => {}",
                emit_ts_value_call(inner, trim, field_label, "item")
            );
            format!("parseListVal({expr}, {field_label:?}, {inner_fn})")
        }
    }
}

fn opt_usize_ts(v: Option<usize>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    }
}

fn opt_i64_ts(v: Option<i64>) -> String {
    match v {
        Some(n) => n.to_string(),
        None => "null".to_string(),
    }
}

const TS_HELPERS: &str = r#"function invalid(field: string, message: string): ParseResult<never> {
  return { ok: false, code: "invalid", field, message };
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function findField(obj: Record<string, unknown>, keys: string[]): unknown {
  for (const k of keys) {
    if (Object.prototype.hasOwnProperty.call(obj, k) && obj[k] !== undefined && obj[k] !== null) {
      return obj[k];
    }
  }
  for (const k of keys) {
    if (Object.prototype.hasOwnProperty.call(obj, k)) {
      return obj[k];
    }
  }
  return undefined;
}

function parseStringVal(
  raw: unknown,
  field: string,
  trim: boolean,
  min: number | null,
  max: number | null,
): ParseResult<string> {
  if (typeof raw !== "string") return invalid(field, "expected string");
  const s = trim ? raw.trim() : raw;
  const len = [...s].length;
  if (min !== null && len < min) return invalid(field, `length ${len} < min ${min}`);
  if (max !== null && len > max) return invalid(field, `length ${len} > max ${max}`);
  return { ok: true, value: s };
}

function parseEmailVal(
  raw: unknown,
  field: string,
  trim: boolean,
  min: number | null,
  max: number | null,
): ParseResult<string> {
  const base = parseStringVal(raw, field, trim, min, max);
  if (!base.ok) return base;
  const s = base.value;
  if (/\s/.test(s)) return invalid(field, "email cannot contain whitespace");
  const parts = s.split("@");
  if (parts.length !== 2 || !parts[0] || !parts[1]) return invalid(field, "invalid email address");
  const domain = parts[1];
  if (!domain.includes(".") || domain.startsWith(".") || domain.endsWith(".") || domain.includes("..")) {
    return invalid(field, "invalid email domain");
  }
  return { ok: true, value: s };
}

function parseIso8601Val(raw: unknown, field: string, trim: boolean): ParseResult<string> {
  const base = parseStringVal(raw, field, trim, 10, 64);
  if (!base.ok) return base;
  const s = base.value;
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[Tt](\d{2}):(\d{2}):(\d{2})(?:\.\d+)?([Zz]|[+-]\d{2}:\d{2}))?$/.exec(s);
  if (!m) return invalid(field, `invalid iso8601 timestamp: ${s}`);
  const month = Number(m[2]);
  const day = Number(m[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return invalid(field, `invalid iso8601 date: ${s}`);
  if (m[4] !== undefined) {
    const hour = Number(m[4]);
    const min = Number(m[5]);
    const sec = Number(m[6]);
    if (hour > 23 || min > 59 || sec > 59) return invalid(field, `invalid iso8601 time: ${s}`);
    const tz = m[7];
    if (tz !== "Z" && tz !== "z") {
      const oh = Number(tz.slice(1, 3));
      const om = Number(tz.slice(4, 6));
      if (oh > 23 || om > 59) return invalid(field, `invalid iso8601 offset: ${s}`);
    }
  }
  return { ok: true, value: s };
}

function parseIntVal(raw: unknown, field: string, min: number | null, max: number | null): ParseResult<number> {
  if (typeof raw !== "number" || !Number.isInteger(raw)) return invalid(field, "expected integer");
  if (min !== null && raw < min) return invalid(field, `value ${raw} < min ${min}`);
  if (max !== null && raw > max) return invalid(field, `value ${raw} > max ${max}`);
  return { ok: true, value: raw };
}

function parseBoolVal(raw: unknown, field: string): ParseResult<boolean> {
  if (typeof raw !== "boolean") return invalid(field, "expected boolean");
  return { ok: true, value: raw };
}

function parseListVal<T>(
  raw: unknown,
  field: string,
  parseItem: (item: unknown) => ParseResult<T>,
): ParseResult<T[]> {
  if (!Array.isArray(raw)) return invalid(field, "expected array");
  const out: T[] = [];
  for (const item of raw) {
    const res = parseItem(item);
    if (!res.ok) return res;
    out.push(res.value);
  }
  return { ok: true, value: out };
}"#;
