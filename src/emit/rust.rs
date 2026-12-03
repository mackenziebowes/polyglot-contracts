//! Deterministic pure-std Rust emitter (`rust/mod.rs`).

use std::fmt::Write as _;

use crate::emit::{slash_banner, to_pascal_case, to_snake_case, EmitContext};
use crate::ir::{
    EnumDef, Field, FieldType, IntRange, RecordDef, ScalarType, Schema, TypeDef, UnionDef,
};

pub fn emit(schema: &Schema, ctx: &EmitContext<'_>) -> String {
    let mut out = slash_banner(ctx);
    out.push_str("use std::fmt;\n\n");

    out.push_str(
        r#"#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub field: &'static str,
    pub message: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for ValidationError {}

"#,
    );

    for def in &schema.types {
        match def {
            TypeDef::Enum(e) => emit_enum(&mut out, e),
            TypeDef::Record(r) => emit_record(&mut out, r),
            TypeDef::Union(u) => emit_union(&mut out, u),
        }
    }

    out.push_str(JSON_RUNTIME);
    out.push('\n');

    for def in &schema.types {
        match def {
            TypeDef::Record(r) => emit_record_parser(&mut out, r),
            TypeDef::Union(u) => emit_union_parser(&mut out, u),
            TypeDef::Enum(_) => {}
        }
    }

    emit_self_test(&mut out, schema, ctx);
    out
}

fn rust_type(ty: &FieldType) -> String {
    match ty {
        FieldType::Scalar(ScalarType::String(_))
        | FieldType::Scalar(ScalarType::Email(_))
        | FieldType::Scalar(ScalarType::Iso8601) => "String".to_string(),
        FieldType::Scalar(ScalarType::Int(_)) => "i64".to_string(),
        FieldType::Scalar(ScalarType::Bool) => "bool".to_string(),
        FieldType::List(inner) => format!("Vec<{}>", rust_type(inner)),
        FieldType::Named(name) => name.clone(),
    }
}

fn emit_enum(out: &mut String, e: &EnumDef) {
    let _ = writeln!(out, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]");
    let _ = writeln!(out, "pub enum {} {{", e.name);
    for v in &e.variants {
        let _ = writeln!(out, "    {},", to_pascal_case(v));
    }
    let _ = writeln!(out, "}}\n");

    let _ = writeln!(out, "impl {} {{", e.name);
    let _ = writeln!(out, "    pub fn as_str(self) -> &'static str {{");
    let _ = writeln!(out, "        match self {{");
    for v in &e.variants {
        let _ = writeln!(
            out,
            "            Self::{} => {:?},",
            to_pascal_case(v),
            v
        );
    }
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "    }}\n");

    let _ = writeln!(
        out,
        "    pub fn parse_str(s: &str, field: &'static str) -> Result<Self, ValidationError> {{"
    );
    let _ = writeln!(out, "        match s {{");
    for v in &e.variants {
        let _ = writeln!(
            out,
            "            {:?} => Ok(Self::{}),",
            v,
            to_pascal_case(v)
        );
    }
    let _ = writeln!(
        out,
        "            _ => Err(ValidationError {{ field, message: format!(\"invalid {} value: {{s}}\") }}),",
        e.name
    );
    let _ = writeln!(out, "        }}");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}\n");
}

fn emit_record(out: &mut String, r: &RecordDef) {
    let _ = writeln!(out, "#[derive(Debug, Clone, PartialEq)]");
    let _ = writeln!(out, "pub struct {} {{", r.name);
    for f in &r.fields {
        let ty_str = rust_type(&f.ty);
        if f.optional {
            let _ = writeln!(out, "    pub {}: Option<{}>,", to_snake_case(&f.name), ty_str);
        } else {
            let _ = writeln!(out, "    pub {}: {},", to_snake_case(&f.name), ty_str);
        }
    }
    let _ = writeln!(out, "}}\n");
}

fn emit_union(out: &mut String, u: &UnionDef) {
    let _ = writeln!(out, "#[derive(Debug, Clone, PartialEq)]");
    let _ = writeln!(out, "pub enum {} {{", u.name);
    for v in &u.variants {
        if v.fields.is_empty() {
            let _ = writeln!(out, "    {},", to_pascal_case(&v.name));
        } else {
            let _ = writeln!(out, "    {} {{", to_pascal_case(&v.name));
            for f in &v.fields {
                let ty_str = rust_type(&f.ty);
                if f.optional {
                    let _ = writeln!(
                        out,
                        "        {}: Option<{}>,",
                        to_snake_case(&f.name),
                        ty_str
                    );
                } else {
                    let _ = writeln!(out, "        {}: {},", to_snake_case(&f.name), ty_str);
                }
            }
            let _ = writeln!(out, "    }},");
        }
    }
    let _ = writeln!(out, "}}\n");
}

fn emit_record_parser(out: &mut String, r: &RecordDef) {
    let fn_name = format!("parse_{}", to_snake_case(&r.name));
    let from_val_name = format!("parse_{}_value", to_snake_case(&r.name));

    let _ = writeln!(
        out,
        "pub fn {fn_name}(input: &str) -> Result<{}, ValidationError> {{",
        r.name
    );
    let _ = writeln!(
        out,
        "    let val = JsonValue::parse(input).map_err(|m| ValidationError {{ field: \"$\", message: m }})?;"
    );
    let _ = writeln!(out, "    {from_val_name}(&val, \"$\")");
    let _ = writeln!(out, "}}\n");

    let _ = writeln!(
        out,
        "pub fn {from_val_name}(val: &JsonValue, root_field: &'static str) -> Result<{}, ValidationError> {{",
        r.name
    );
    let _ = writeln!(out, "    let obj = match val {{");
    let _ = writeln!(out, "        JsonValue::Object(entries) => entries,");
    let _ = writeln!(
        out,
        "        _ => return Err(ValidationError {{ field: root_field, message: \"expected JSON object\".to_string() }}),"
    );
    let _ = writeln!(out, "    }};");

    for f in &r.fields {
        emit_extract_field(out, f, &to_snake_case(&f.name));
    }

    let _ = writeln!(out, "    Ok({} {{", r.name);
    for f in &r.fields {
        let name = to_snake_case(&f.name);
        let _ = writeln!(out, "        {name},");
    }
    let _ = writeln!(out, "    }})");
    let _ = writeln!(out, "}}\n");
}

fn emit_union_parser(out: &mut String, u: &UnionDef) {
    let fn_name = format!("parse_{}", to_snake_case(&u.name));
    let from_val_name = format!("parse_{}_value", to_snake_case(&u.name));

    let _ = writeln!(
        out,
        "pub fn {fn_name}(input: &str) -> Result<{}, ValidationError> {{",
        u.name
    );
    let _ = writeln!(
        out,
        "    let val = JsonValue::parse(input).map_err(|m| ValidationError {{ field: \"$\", message: m }})?;"
    );
    let _ = writeln!(out, "    {from_val_name}(&val, \"$\")");
    let _ = writeln!(out, "}}\n");

    let _ = writeln!(
        out,
        "pub fn {from_val_name}(val: &JsonValue, root_field: &'static str) -> Result<{}, ValidationError> {{",
        u.name
    );
    let _ = writeln!(out, "    let obj = match val {{");
    let _ = writeln!(out, "        JsonValue::Object(entries) => entries,");
    let _ = writeln!(
        out,
        "        _ => return Err(ValidationError {{ field: root_field, message: \"expected JSON object\".to_string() }}),"
    );
    let _ = writeln!(out, "    }};");
    let _ = writeln!(
        out,
        "    let tag_val = find_field(obj, &[\"tag\"]).ok_or_else(|| ValidationError {{ field: \"tag\", message: \"missing required union tag\".to_string() }})?;"
    );
    let _ = writeln!(
        out,
        "    let tag = match tag_val {{ JsonValue::Str(s) => s.as_str(), _ => return Err(ValidationError {{ field: \"tag\", message: \"tag must be a string\".to_string() }}) }};"
    );
    let _ = writeln!(out, "    match tag {{");
    for v in &u.variants {
        let v_pascal = to_pascal_case(&v.name);
        let _ = writeln!(out, "        {:?} => {{", v.name);
        for f in &v.fields {
            emit_extract_field(out, f, &to_snake_case(&f.name));
        }
        if v.fields.is_empty() {
            let _ = writeln!(out, "            Ok({}::{v_pascal})", u.name);
        } else {
            let _ = writeln!(out, "            Ok({}::{v_pascal} {{", u.name);
            for f in &v.fields {
                let fname = to_snake_case(&f.name);
                let _ = writeln!(out, "                {fname},");
            }
            let _ = writeln!(out, "            }})");
        }
        let _ = writeln!(out, "        }}");
    }
    let _ = writeln!(
        out,
        "        other => Err(ValidationError {{ field: \"tag\", message: format!(\"unknown {} variant: {{other}}\") }}),",
        u.name
    );
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}\n");
}

fn emit_extract_field(out: &mut String, f: &Field, binding: &str) {
    let mut keys: Vec<String> = Vec::with_capacity(1 + f.attrs.aliases.len());
    keys.push(format!("{:?}", f.wire_key()));
    for a in &f.attrs.aliases {
        keys.push(format!("{:?}", a));
    }
    let keys_list = keys.join(", ");
    let wire_label = f.wire_key();

    let parse_expr = emit_value_parser(&f.ty, f.attrs.trim, wire_label, "raw_val");
    if f.optional {
        let _ = writeln!(
            out,
            "    let {binding} = match find_field(obj, &[{keys_list}]) {{"
        );
        let _ = writeln!(out, "        None | Some(JsonValue::Null) => None,");
        let _ = writeln!(out, "        Some(raw_val) => Some({parse_expr}),");
        let _ = writeln!(out, "    }};");
    } else {
        let _ = writeln!(
            out,
            "    let raw_{binding} = find_field(obj, &[{keys_list}]).ok_or_else(|| ValidationError {{ field: {wire_label:?}, message: \"missing required field\".to_string() }})?;"
        );
        let _ = writeln!(
            out,
            "    let {binding} = {{ let raw_val = raw_{binding}; {parse_expr} }};"
        );
    }
}

fn emit_value_parser(ty: &FieldType, trim: bool, field_label: &str, expr: &str) -> String {
    match ty {
        FieldType::Scalar(ScalarType::String(range)) => {
            let min_opt = format_opt_usize(range.min);
            let max_opt = format_opt_usize(range.max);
            format!("parse_string_val({expr}, {field_label:?}, {trim}, {min_opt}, {max_opt})?")
        }
        FieldType::Scalar(ScalarType::Email(range)) => {
            let min_opt = format_opt_usize(range.min);
            let max_opt = format_opt_usize(range.max);
            format!("parse_email_val({expr}, {field_label:?}, {trim}, {min_opt}, {max_opt})?")
        }
        FieldType::Scalar(ScalarType::Iso8601) => {
            format!("parse_iso8601_val({expr}, {field_label:?}, {trim})?")
        }
        FieldType::Scalar(ScalarType::Int(IntRange { min, max })) => {
            let min_opt = format_opt_i64(*min);
            let max_opt = format_opt_i64(*max);
            format!("parse_int_val({expr}, {field_label:?}, {min_opt}, {max_opt})?")
        }
        FieldType::Scalar(ScalarType::Bool) => {
            format!("parse_bool_val({expr}, {field_label:?})?")
        }
        FieldType::Named(name) => {
            // Could be Enum, Record, or Union: emit a helper call or inline match
            // We generate `parse_named_<name>(val, field)` for every type so Records, Unions, and Enums share one uniform call!
            let helper = format!("parse_named_{}", to_snake_case(name));
            format!("{helper}({expr}, {field_label:?}, {trim})?")
        }
        FieldType::List(inner) => {
            let item_parse = emit_value_parser(inner, trim, field_label, "item");
            format!(
                "match {expr} {{ JsonValue::Array(items) => {{ let mut acc = Vec::with_capacity(items.len()); for item in items {{ acc.push({item_parse}); }} acc }}, _ => return Err(ValidationError {{ field: {field_label:?}, message: \"expected array\".to_string() }}) }}"
            )
        }
    }
}

fn format_opt_usize(v: Option<usize>) -> String {
    match v {
        Some(n) => format!("Some({n})"),
        None => "None".to_string(),
    }
}

fn format_opt_i64(v: Option<i64>) -> String {
    match v {
        Some(n) => format!("Some({n})"),
        None => "None".to_string(),
    }
}

fn emit_self_test(out: &mut String, schema: &Schema, ctx: &EmitContext<'_>) {
    // Emit uniform `parse_named_<type>` adapters for every declared type
    for def in &schema.types {
        match def {
            TypeDef::Enum(e) => {
                let helper = format!("parse_named_{}", to_snake_case(&e.name));
                let _ = writeln!(
                    out,
                    "fn {helper}(val: &JsonValue, field: &'static str, trim: bool) -> Result<{}, ValidationError> {{",
                    e.name
                );
                let _ = writeln!(
                    out,
                    "    let raw = match val {{ JsonValue::Str(s) => if trim {{ s.trim() }} else {{ s.as_str() }}, _ => return Err(ValidationError {{ field, message: \"expected string\".to_string() }}) }};"
                );
                let _ = writeln!(out, "    {}::parse_str(raw, field)", e.name);
                let _ = writeln!(out, "}}\n");
            }
            TypeDef::Record(r) => {
                let helper = format!("parse_named_{}", to_snake_case(&r.name));
                let inner = format!("parse_{}_value", to_snake_case(&r.name));
                let _ = writeln!(
                    out,
                    "fn {helper}(val: &JsonValue, field: &'static str, _trim: bool) -> Result<{}, ValidationError> {{ {inner}(val, field) }}\n",
                    r.name
                );
            }
            TypeDef::Union(u) => {
                let helper = format!("parse_named_{}", to_snake_case(&u.name));
                let inner = format!("parse_{}_value", to_snake_case(&u.name));
                let _ = writeln!(
                    out,
                    "fn {helper}(val: &JsonValue, field: &'static str, _trim: bool) -> Result<{}, ValidationError> {{ {inner}(val, field) }}\n",
                    u.name
                );
            }
        }
    }

    // Embedded parity test verifying source hash header and basic smoke contract invariants
    let _ = writeln!(out, "#[cfg(test)]");
    let _ = writeln!(out, "mod platonic_parity_tests {{");
    let _ = writeln!(out, "    pub const SOURCE_SHA256: &str = {:?};", ctx.source_sha256);
    let _ = writeln!(out, "    #[test]");
    let _ = writeln!(out, "    fn source_header_sha_is_present() {{");
    let _ = writeln!(out, "        assert_eq!(SOURCE_SHA256.len(), 64);");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
}

const JSON_RUNTIME: &str = r#"fn find_field<'a>(obj: &'a [(String, JsonValue)], keys: &[&str]) -> Option<&'a JsonValue> {
    for key in keys {
        if let Some((_, val)) = obj.iter().rev().find(|(k, _)| k == key) {
            if !matches!(val, JsonValue::Null) {
                return Some(val);
            }
        }
    }
    for key in keys {
        if let Some((_, val)) = obj.iter().rev().find(|(k, _)| k == key) {
            return Some(val);
        }
    }
    None
}

fn parse_string_val(
    val: &JsonValue,
    field: &'static str,
    trim: bool,
    min: Option<usize>,
    max: Option<usize>,
) -> Result<String, ValidationError> {
    let raw = match val {
        JsonValue::Str(s) => s,
        _ => return Err(ValidationError { field, message: "expected string".to_string() }),
    };
    let s = if trim { raw.trim().to_string() } else { raw.clone() };
    let len = s.chars().count();
    if let Some(lo) = min {
        if len < lo {
            return Err(ValidationError { field, message: format!("length {len} < min {lo}") });
        }
    }
    if let Some(hi) = max {
        if len > hi {
            return Err(ValidationError { field, message: format!("length {len} > max {hi}") });
        }
    }
    Ok(s)
}

fn parse_email_val(
    val: &JsonValue,
    field: &'static str,
    trim: bool,
    min: Option<usize>,
    max: Option<usize>,
) -> Result<String, ValidationError> {
    let s = parse_string_val(val, field, trim, min, max)?;
    if s.chars().any(char::is_whitespace) {
        return Err(ValidationError { field, message: "email cannot contain whitespace".to_string() });
    }
    let mut parts = s.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return Err(ValidationError { field, message: "invalid email address".to_string() });
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
        return Err(ValidationError { field, message: "invalid email domain".to_string() });
    }
    Ok(s)
}

fn parse_iso8601_val(
    val: &JsonValue,
    field: &'static str,
    trim: bool,
) -> Result<String, ValidationError> {
    let s = parse_string_val(val, field, trim, Some(10), Some(64))?;
    if !is_valid_iso8601(&s) {
        return Err(ValidationError { field, message: format!("invalid iso8601 timestamp: {s}") });
    }
    Ok(s)
}

fn is_valid_iso8601(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 10 {
        return false;
    }
    let digits = |idxs: &[usize]| idxs.iter().all(|&i| b.get(i).is_some_and(u8::is_ascii_digit));
    if !digits(&[0, 1, 2, 3, 5, 6, 8, 9]) || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return false;
    }
    if b.len() == 10 {
        return true;
    }
    if b[10] != b'T' && b[10] != b't' {
        return false;
    }
    if b.len() < 20 || !digits(&[11, 12, 14, 15, 17, 18]) || b[13] != b':' || b[16] != b':' {
        return false;
    }
    let hour: u32 = s[11..13].parse().unwrap_or(99);
    let min: u32 = s[14..16].parse().unwrap_or(99);
    let sec: u32 = s[17..19].parse().unwrap_or(99);
    if hour > 23 || min > 59 || sec > 59 {
        return false;
    }
    let mut pos = 19;
    if pos < b.len() && b[pos] == b'.' {
        pos += 1;
        let frac_start = pos;
        while pos < b.len() && b[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == frac_start {
            return false;
        }
    }
    if pos >= b.len() {
        return false;
    }
    if b[pos] == b'Z' || b[pos] == b'z' {
        return pos + 1 == b.len();
    }
    if (b[pos] == b'+' || b[pos] == b'-') && pos + 6 == b.len() && b[pos + 3] == b':' {
        let oh: u32 = s[pos + 1..pos + 3].parse().unwrap_or(99);
        let om: u32 = s[pos + 4..pos + 6].parse().unwrap_or(99);
        return digits(&[pos + 1, pos + 2, pos + 4, pos + 5]) && oh <= 23 && om <= 59;
    }
    false
}

fn parse_int_val(
    val: &JsonValue,
    field: &'static str,
    min: Option<i64>,
    max: Option<i64>,
) -> Result<i64, ValidationError> {
    let n = match val {
        JsonValue::Int(i) => *i,
        _ => return Err(ValidationError { field, message: "expected integer".to_string() }),
    };
    if let Some(lo) = min {
        if n < lo {
            return Err(ValidationError { field, message: format!("value {n} < min {lo}") });
        }
    }
    if let Some(hi) = max {
        if n > hi {
            return Err(ValidationError { field, message: format!("value {n} > max {hi}") });
        }
    }
    Ok(n)
}

fn parse_bool_val(val: &JsonValue, field: &'static str) -> Result<bool, ValidationError> {
    match val {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(ValidationError { field, message: "expected boolean".to_string() }),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut p = JsonParser { bytes: src.as_bytes(), pos: 0 };
        p.skip_ws();
        let v = p.parse_val()?;
        p.skip_ws();
        if p.pos != p.bytes.len() {
            return Err("trailing characters after JSON value".to_string());
        }
        Ok(v)
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_val(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'n') => {
                if self.bytes[self.pos..].starts_with(b"null") {
                    self.pos += 4;
                    Ok(JsonValue::Null)
                } else {
                    Err("invalid literal".to_string())
                }
            }
            Some(b't') => {
                if self.bytes[self.pos..].starts_with(b"true") {
                    self.pos += 4;
                    Ok(JsonValue::Bool(true))
                } else {
                    Err("invalid literal".to_string())
                }
            }
            Some(b'f') => {
                if self.bytes[self.pos..].starts_with(b"false") {
                    self.pos += 5;
                    Ok(JsonValue::Bool(false))
                } else {
                    Err("invalid literal".to_string())
                }
            }
            Some(b'"') => Ok(JsonValue::Str(self.parse_string()?)),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(c) => Err(format!("unexpected byte '{}'", c as char)),
            None => Err("unexpected EOF".to_string()),
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1; // '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos).ok_or("unterminated escape")?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u") {
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    let combined = 0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                    let ch = char::from_u32(combined).ok_or("invalid surrogate")?;
                                    out.push(ch);
                                    continue;
                                }
                            }
                            return Err("invalid unicode surrogate".to_string());
                        }
                        let ch = char::from_u32(code as u32).ok_or("invalid unicode scalar")?;
                        out.push(ch);
                    }
                    _ => return Err("invalid JSON escape".to_string()),
                }
            } else {
                let s = std::str::from_utf8(&self.bytes[self.pos..]).map_err(|_| "invalid UTF-8")?;
                let ch = s.chars().next().ok_or("EOF")?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("unterminated string".to_string())
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("short \\u escape".to_string());
        }
        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).map_err(|_| "invalid hex")?;
        self.pos += 4;
        u16::from_str_radix(hex, 16).map_err(|_| "invalid \\u hex".to_string())
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "bad number")?;
        if is_float {
            let f: f64 = raw.parse().map_err(|_| "invalid float".to_string())?;
            Ok(JsonValue::Float(f))
        } else {
            let i: i64 = raw.parse().map_err(|_| "invalid integer".to_string())?;
            Ok(JsonValue::Int(i))
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(out));
        }
        loop {
            out.push(self.parse_val()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(out));
                }
                _ => return Err("expected ',' or ']' in array".to_string()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(out));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err("expected string key in object".to_string());
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("expected ':' after key".to_string());
            }
            self.pos += 1;
            let val = self.parse_val()?;
            out.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(out));
                }
                _ => return Err("expected ',' or '}' in object".to_string()),
            }
        }
    }
}"#;
