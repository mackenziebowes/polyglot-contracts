//! Pure Intermediate Representation (IR) for platonic-types contracts.

use std::collections::{HashMap, HashSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    pub types: Vec<TypeDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeDef {
    Enum(EnumDef),
    Record(RecordDef),
    Union(UnionDef),
}

impl TypeDef {
    pub fn name(&self) -> &str {
        match self {
            TypeDef::Enum(e) => &e.name,
            TypeDef::Record(r) => &r.name,
            TypeDef::Union(u) => &u.name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDef {
    pub name: String,
    pub table: Option<String>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionDef {
    pub name: String,
    pub variants: Vec<UnionVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnionVariant {
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub optional: bool,
    pub ty: FieldType,
    pub attrs: FieldAttrs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldType {
    Scalar(ScalarType),
    List(Box<FieldType>),
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarType {
    String(LenRange),
    Email(LenRange),
    Iso8601,
    Int(IntRange),
    Bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LenRange {
    pub min: Option<usize>,
    pub max: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntRange {
    pub min: Option<i64>,
    pub max: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FieldAttrs {
    pub wire: Option<String>,
    pub aliases: Vec<String>,
    pub trim: bool,
}

impl Field {
    /// Primary wire key on JSON payloads (`@wire` if set, otherwise field name).
    pub fn wire_key(&self) -> &str {
        self.attrs.wire.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrError {
    pub message: String,
    pub hint: String,
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IR error: {}\n  hint: {}", self.message, self.hint)
    }
}

impl std::error::Error for IrError {}

/// Validate structural and semantic invariants of a parsed `Schema`.
pub fn validate_schema(schema: &Schema) -> Result<(), IrError> {
    let mut type_map: HashMap<&str, &TypeDef> = HashMap::new();
    let mut table_names: HashSet<&str> = HashSet::new();

    for def in &schema.types {
        let name = def.name();
        if type_map.insert(name, def).is_some() {
            return Err(IrError {
                message: format!("duplicate type definition `{name}`"),
                hint: "Give each enum, record, or union a unique PascalCase name.".to_string(),
            });
        }
        if let TypeDef::Record(rec) = def {
            if let Some(table) = rec.table.as_deref() {
                if !table_names.insert(table) {
                    return Err(IrError {
                        message: format!("duplicate @table(\"{table}\") across records"),
                        hint: "Each @table(\"name\") must map to a distinct SQL table.".to_string(),
                    });
                }
            }
        }
    }

    for def in &schema.types {
        match def {
            TypeDef::Enum(e) => {
                if e.variants.is_empty() {
                    return Err(IrError {
                        message: format!("enum `{}` has no variants", e.name),
                        hint: "Add at least one variant, e.g. `enum Status { active paused }`."
                            .to_string(),
                    });
                }
                let mut seen = HashSet::new();
                for v in &e.variants {
                    if !seen.insert(v.as_str()) {
                        return Err(IrError {
                            message: format!("duplicate variant `{v}` in enum `{}`", e.name),
                            hint: "Variant names inside an enum must be unique.".to_string(),
                        });
                    }
                }
            }
            TypeDef::Record(rec) => validate_fields(&rec.name, &rec.fields, &type_map)?,
            TypeDef::Union(u) => {
                if u.variants.is_empty() {
                    return Err(IrError {
                        message: format!("union `{}` has no variants", u.name),
                        hint: "Add at least one tagged variant, e.g. `Pending { at: iso8601 }`."
                            .to_string(),
                    });
                }
                let mut seen_vars = HashSet::new();
                for var in &u.variants {
                    if !seen_vars.insert(var.name.as_str()) {
                        return Err(IrError {
                            message: format!(
                                "duplicate variant `{}` in union `{}`",
                                var.name, u.name
                            ),
                            hint: "Union variant names must be unique.".to_string(),
                        });
                    }
                    let ctx = format!("{}::{}", u.name, var.name);
                    validate_fields(&ctx, &var.fields, &type_map)?;
                }
            }
        }
    }

    detect_cycles(schema, &type_map)?;
    Ok(())
}

fn validate_fields(
    owner: &str,
    fields: &[Field],
    type_map: &HashMap<&str, &TypeDef>,
) -> Result<(), IrError> {
    let mut seen_names = HashSet::new();
    let mut seen_wire_keys = HashMap::<&str, &str>::new();

    for f in fields {
        if !seen_names.insert(f.name.as_str()) {
            return Err(IrError {
                message: format!("duplicate field `{}` in `{owner}`", f.name),
                hint: "Field names inside a record or variant must be unique.".to_string(),
            });
        }

        let primary = f.wire_key();
        if let Some(prev) = seen_wire_keys.insert(primary, &f.name) {
            return Err(IrError {
                message: format!(
                    "wire key `{primary}` on field `{}` collides with field `{prev}` in `{owner}`",
                    f.name
                ),
                hint: "Each field's primary wire key and @alias values must be distinct."
                    .to_string(),
            });
        }
        for alias in &f.attrs.aliases {
            if let Some(prev) = seen_wire_keys.insert(alias.as_str(), &f.name) {
                return Err(IrError {
                    message: format!(
                        "@alias(\"{alias}\") on `{}` collides with wire key from `{prev}` in `{owner}`",
                        f.name
                    ),
                    hint: "Aliases cannot match another field's name, @wire, or @alias."
                        .to_string(),
                });
            }
        }

        validate_field_type(owner, &f.name, &f.ty, type_map)?;
    }
    Ok(())
}

fn validate_field_type(
    owner: &str,
    field_name: &str,
    ty: &FieldType,
    type_map: &HashMap<&str, &TypeDef>,
) -> Result<(), IrError> {
    match ty {
        FieldType::Scalar(scalar) => match scalar {
            ScalarType::String(r) | ScalarType::Email(r) => {
                if let (Some(min), Some(max)) = (r.min, r.max) {
                    if min > max {
                        return Err(IrError {
                            message: format!(
                                "invalid length range ({min}..={max}) on `{owner}.{field_name}`"
                            ),
                            hint: "Use `min..=max` where min <= max, or `(<= max)`.".to_string(),
                        });
                    }
                }
            }
            ScalarType::Int(r) => {
                if let (Some(min), Some(max)) = (r.min, r.max) {
                    if min > max {
                        return Err(IrError {
                            message: format!(
                                "invalid int range ({min}..={max}) on `{owner}.{field_name}`"
                            ),
                            hint: "Use `min..=max` where min <= max.".to_string(),
                        });
                    }
                }
            }
            ScalarType::Iso8601 | ScalarType::Bool => {}
        },
        FieldType::List(inner) => validate_field_type(owner, field_name, inner, type_map)?,
        FieldType::Named(target) => {
            if !type_map.contains_key(target.as_str()) {
                return Err(IrError {
                    message: format!(
                        "unknown type `{target}` referenced by `{owner}.{field_name}`"
                    ),
                    hint: "Define the enum, record, or union in this .pt file, or use a built-in scalar (`string`, `email`, `iso8601`, `int`, `bool`).".to_string(),
                });
            }
        }
    }
    Ok(())
}

fn detect_cycles(schema: &Schema, type_map: &HashMap<&str, &TypeDef>) -> Result<(), IrError> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Visiting,
        Visited,
    }

    fn collect_refs<'a>(ty: &'a FieldType, out: &mut Vec<&'a str>) {
        match ty {
            FieldType::Scalar(_) => {}
            FieldType::List(inner) => collect_refs(inner, out),
            FieldType::Named(name) => out.push(name.as_str()),
        }
    }

    fn visit<'a>(
        name: &'a str,
        type_map: &HashMap<&'a str, &'a TypeDef>,
        states: &mut HashMap<&'a str, State>,
        stack: &mut Vec<&'a str>,
    ) -> Result<(), IrError> {
        if let Some(state) = states.get(name) {
            if *state == State::Visiting {
                let mut cycle: Vec<&str> = stack
                    .iter()
                    .copied()
                    .skip_while(|&n| n != name)
                    .collect();
                cycle.push(name);
                return Err(IrError {
                    message: format!("cyclic type reference detected: {}", cycle.join(" -> ")),
                    hint: "platonic-types models finite, acyclic contracts; break recursive references.".to_string(),
                });
            }
            return Ok(());
        }

        states.insert(name, State::Visiting);
        stack.push(name);

        let mut refs = Vec::new();
        match type_map.get(name) {
            Some(TypeDef::Enum(_)) | None => {}
            Some(TypeDef::Record(r)) => {
                for f in &r.fields {
                    collect_refs(&f.ty, &mut refs);
                }
            }
            Some(TypeDef::Union(u)) => {
                for v in &u.variants {
                    for f in &v.fields {
                        collect_refs(&f.ty, &mut refs);
                    }
                }
            }
        }

        for dep in refs {
            visit(dep, type_map, states, stack)?;
        }

        stack.pop();
        states.insert(name, State::Visited);
        Ok(())
    }

    let mut states = HashMap::new();
    let mut stack = Vec::new();
    for def in &schema.types {
        visit(def.name(), type_map, &mut states, &mut stack)?;
    }
    Ok(())
}
