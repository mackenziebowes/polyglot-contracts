//! Deterministic golden boundary JSON test vector emitter (`vectors/golden.json`).

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::emit::EmitContext;
use crate::ir::{
    Field, FieldType, IntRange, LenRange, RecordDef, ScalarType, Schema, TypeDef, UnionDef,
};

pub fn emit(schema: &Schema, ctx: &EmitContext<'_>) -> String {
    let types: HashMap<&str, &TypeDef> = schema.types.iter().map(|t| (t.name(), t)).collect();
    let mut cases = Vec::new();

    for def in &schema.types {
        match def {
            TypeDef::Record(r) => emit_record_cases(r, &types, &mut cases),
            TypeDef::Union(u) => emit_union_cases(u, &types, &mut cases),
            TypeDef::Enum(_) => {}
        }
    }

    let mut out = String::new();
    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "  \"source\": {},", json_str(ctx.source_label));
    let _ = writeln!(out, "  \"source_sha256\": {},", json_str(&ctx.source_sha256));
    let _ = writeln!(out, "  \"cases\": [");
    for (idx, c) in cases.iter().enumerate() {
        let comma = if idx + 1 == cases.len() { "" } else { "," };
        let _ = writeln!(out, "    {c}{comma}");
    }
    let _ = writeln!(out, "  ]");
    let _ = writeln!(out, "}}");
    out
}

fn emit_record_cases(
    rec: &RecordDef,
    types: &HashMap<&str, &TypeDef>,
    out: &mut Vec<String>,
) {
    let base_pairs: Vec<(String, String)> = rec
        .fields
        .iter()
        .map(|f| (f.wire_key().to_string(), valid_sample_json(&f.ty, types)))
        .collect();

    // 1. Happy path (all fields populated)
    out.push(format_case(
        &rec.name,
        "valid_all_fields",
        true,
        None,
        &json_obj(&base_pairs),
    ));

    // 2. Optional fields omitted
    if rec.fields.iter().any(|f| f.optional) {
        let req_pairs: Vec<(String, String)> = rec
            .fields
            .iter()
            .filter(|f| !f.optional)
            .map(|f| (f.wire_key().to_string(), valid_sample_json(&f.ty, types)))
            .collect();
        out.push(format_case(
            &rec.name,
            "valid_required_only",
            true,
            None,
            &json_obj(&req_pairs),
        ));
    }

    // 3. Per-field boundary cases
    for (f_idx, f) in rec.fields.iter().enumerate() {
        let key = f.wire_key();

        // Missing required field
        if !f.optional {
            let missing: Vec<(String, String)> = base_pairs
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != f_idx)
                .map(|(_, kv)| kv.clone())
                .collect();
            out.push(format_case(
                &rec.name,
                &format!("invalid_missing_{}", f.name),
                false,
                Some(key),
                &json_obj(&missing),
            ));
        }

        // @trim normalization
        if f.attrs.trim && is_string_like(&f.ty) {
            let mut trimmed_pairs = base_pairs.clone();
            let raw = valid_sample_raw_str(&f.ty, types);
            trimmed_pairs[f_idx].1 = json_str(&format!("  {raw}  "));
            out.push(format_case(
                &rec.name,
                &format!("valid_trim_{}", f.name),
                true,
                None,
                &json_obj(&trimmed_pairs),
            ));
        }

        // @alias fallback and precedence
        for alias in &f.attrs.aliases {
            let mut fallback = base_pairs.clone();
            fallback[f_idx].0 = alias.clone();
            out.push(format_case(
                &rec.name,
                &format!("valid_alias_fallback_{}_{alias}", f.name),
                true,
                None,
                &json_obj(&fallback),
            ));

            let mut both = base_pairs.clone();
            both.push((alias.clone(), json_str("ignored-legacy-value")));
            out.push(format_case(
                &rec.name,
                &format!("valid_alias_primary_wins_{}_{alias}", f.name),
                true,
                None,
                &json_obj(&both),
            ));
        }

        // Scalar bounds & type checks
        emit_field_bound_cases(&rec.name, f, f_idx, &base_pairs, types, out);
    }
}

fn emit_field_bound_cases(
    target: &str,
    f: &Field,
    f_idx: usize,
    base_pairs: &[(String, String)],
    types: &HashMap<&str, &TypeDef>,
    out: &mut Vec<String>,
) {
    let key = f.wire_key();
    match &f.ty {
        FieldType::Scalar(ScalarType::String(r)) => {
            emit_len_cases(target, &f.name, key, f_idx, base_pairs, *r, f.attrs.trim, false, out);
        }
        FieldType::Scalar(ScalarType::Email(r)) => {
            emit_len_cases(target, &f.name, key, f_idx, base_pairs, *r, f.attrs.trim, true, out);
            let mut bad_email = base_pairs.to_vec();
            bad_email[f_idx].1 = json_str("not-an-email");
            out.push(format_case(
                target,
                &format!("invalid_email_{}", f.name),
                false,
                Some(key),
                &json_obj(&bad_email),
            ));
        }
        FieldType::Scalar(ScalarType::Iso8601) => {
            let mut bad_iso = base_pairs.to_vec();
            bad_iso[f_idx].1 = json_str("not-a-timestamp");
            out.push(format_case(
                target,
                &format!("invalid_iso8601_{}", f.name),
                false,
                Some(key),
                &json_obj(&bad_iso),
            ));
        }
        FieldType::Scalar(ScalarType::Int(IntRange { min, max })) => {
            if let Some(lo) = min {
                let mut below = base_pairs.to_vec();
                below[f_idx].1 = (lo - 1).to_string();
                out.push(format_case(
                    target,
                    &format!("invalid_below_min_{}", f.name),
                    false,
                    Some(key),
                    &json_obj(&below),
                ));
            }
            if let Some(hi) = max {
                let mut above = base_pairs.to_vec();
                above[f_idx].1 = (hi + 1).to_string();
                out.push(format_case(
                    target,
                    &format!("invalid_above_max_{}", f.name),
                    false,
                    Some(key),
                    &json_obj(&above),
                ));
            }
        }
        FieldType::Named(name) => {
            if matches!(types.get(name.as_str()), Some(TypeDef::Enum(_))) {
                let mut bad_enum = base_pairs.to_vec();
                bad_enum[f_idx].1 = json_str("__invalid_variant__");
                out.push(format_case(
                    target,
                    &format!("invalid_enum_{}", f.name),
                    false,
                    Some(key),
                    &json_obj(&bad_enum),
                ));
            }
        }
        FieldType::Scalar(ScalarType::Bool) | FieldType::List(_) => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_len_cases(
    target: &str,
    field_name: &str,
    key: &str,
    f_idx: usize,
    base_pairs: &[(String, String)],
    range: LenRange,
    trim: bool,
    is_email: bool,
    out: &mut Vec<String>,
) {
    if let Some(lo) = range.min {
        if lo > 0 {
            let mut short = base_pairs.to_vec();
            short[f_idx].1 = json_str(&"a".repeat(lo - 1));
            out.push(format_case(
                target,
                &format!("invalid_below_min_len_{field_name}"),
                false,
                Some(key),
                &json_obj(&short),
            ));
            if trim && !is_email {
                let mut ws = base_pairs.to_vec();
                ws[f_idx].1 = json_str(&" ".repeat(lo + 2));
                out.push(format_case(
                    target,
                    &format!("invalid_whitespace_only_{field_name}"),
                    false,
                    Some(key),
                    &json_obj(&ws),
                ));
            }
        }
    }
    if let Some(hi) = range.max {
        let valid_exact = if is_email {
            make_email_of_len(hi)
        } else {
            Some("a".repeat(hi))
        };
        if let Some(s) = valid_exact {
            let mut exact = base_pairs.to_vec();
            exact[f_idx].1 = json_str(&s);
            out.push(format_case(
                target,
                &format!("valid_exact_max_len_{field_name}"),
                true,
                None,
                &json_obj(&exact),
            ));
        }

        let too_long = if is_email {
            make_email_of_len(hi + 1).unwrap_or_else(|| "a".repeat(hi + 1))
        } else {
            "a".repeat(hi + 1)
        };
        let mut over = base_pairs.to_vec();
        over[f_idx].1 = json_str(&too_long);
        out.push(format_case(
            target,
            &format!("invalid_above_max_len_{field_name}"),
            false,
            Some(key),
            &json_obj(&over),
        ));
    }
}

fn emit_union_cases(
    u: &UnionDef,
    types: &HashMap<&str, &TypeDef>,
    out: &mut Vec<String>,
) {
    for v in &u.variants {
        let mut pairs = vec![("tag".to_string(), json_str(&v.name))];
        for f in &v.fields {
            pairs.push((f.wire_key().to_string(), valid_sample_json(&f.ty, types)));
        }
        out.push(format_case(
            &u.name,
            &format!("valid_variant_{}", v.name),
            true,
            None,
            &json_obj(&pairs),
        ));
    }

    let bad = vec![("tag".to_string(), json_str("__UnknownVariant__"))];
    out.push(format_case(
        &u.name,
        "invalid_unknown_tag",
        false,
        Some("tag"),
        &json_obj(&bad),
    ));
}

fn make_email_of_len(total: usize) -> Option<String> {
    let suffix = "@example.com";
    if total <= suffix.len() {
        return None;
    }
    let local = "a".repeat(total - suffix.len());
    Some(format!("{local}{suffix}"))
}

fn is_string_like(ty: &FieldType) -> bool {
    matches!(
        ty,
        FieldType::Scalar(ScalarType::String(_))
            | FieldType::Scalar(ScalarType::Email(_))
            | FieldType::Scalar(ScalarType::Iso8601)
    )
}

fn valid_sample_raw_str(ty: &FieldType, types: &HashMap<&str, &TypeDef>) -> String {
    match ty {
        FieldType::Scalar(ScalarType::String(r)) => {
            let n = r.min.unwrap_or(1).max(1);
            let n = r.max.map_or(n, |hi| n.min(hi));
            if n <= 6 {
                "a".repeat(n)
            } else {
                "sample".to_string()
            }
        }
        FieldType::Scalar(ScalarType::Email(r)) => {
            let base = "user@example.com".to_string();
            if let Some(hi) = r.max {
                if base.len() > hi {
                    return make_email_of_len(hi).unwrap_or_else(|| "a@b.c".to_string());
                }
            }
            base
        }
        FieldType::Scalar(ScalarType::Iso8601) => "2026-12-02T14:30:00Z".to_string(),
        FieldType::Named(name) => match types.get(name.as_str()) {
            Some(TypeDef::Enum(e)) => e.variants.first().cloned().unwrap_or_default(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

fn valid_sample_json(ty: &FieldType, types: &HashMap<&str, &TypeDef>) -> String {
    match ty {
        FieldType::Scalar(ScalarType::String(_))
        | FieldType::Scalar(ScalarType::Email(_))
        | FieldType::Scalar(ScalarType::Iso8601) => json_str(&valid_sample_raw_str(ty, types)),
        FieldType::Scalar(ScalarType::Int(r)) => {
            let v = r.min.unwrap_or(1);
            let v = r.max.map_or(v, |hi| v.min(hi));
            v.to_string()
        }
        FieldType::Scalar(ScalarType::Bool) => "true".to_string(),
        FieldType::List(inner) => format!("[{}]", valid_sample_json(inner, types)),
        FieldType::Named(name) => match types.get(name.as_str()) {
            Some(TypeDef::Enum(e)) => json_str(e.variants.first().map(String::as_str).unwrap_or("")),
            Some(TypeDef::Record(r)) => {
                let pairs: Vec<(String, String)> = r
                    .fields
                    .iter()
                    .map(|f| (f.wire_key().to_string(), valid_sample_json(&f.ty, types)))
                    .collect();
                json_obj(&pairs)
            }
            Some(TypeDef::Union(u)) => {
                if let Some(v) = u.variants.first() {
                    let mut pairs = vec![("tag".to_string(), json_str(&v.name))];
                    for f in &v.fields {
                        pairs.push((f.wire_key().to_string(), valid_sample_json(&f.ty, types)));
                    }
                    json_obj(&pairs)
                } else {
                    "{}".to_string()
                }
            }
            None => "null".to_string(),
        },
    }
}

fn json_obj(pairs: &[(String, String)]) -> String {
    let body: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}: {}", json_str(k), v))
        .collect();
    format!("{{{}}}", body.join(", "))
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_case(
    target: &str,
    name: &str,
    valid: bool,
    error_field: Option<&str>,
    input_json: &str,
) -> String {
    let err_part = match error_field {
        Some(f) => json_str(f),
        None => "null".to_string(),
    };
    format!(
        "{{\"target\": {}, \"name\": {}, \"valid\": {}, \"error_field\": {}, \"input\": {}}}",
        json_str(target),
        json_str(name),
        valid,
        err_part,
        input_json
    )
}
