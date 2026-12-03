//! platonic-types library: pure IR -> .pt parser -> deterministic emitters.

pub mod emit;
pub mod grammar;
pub mod hash;
pub mod ir;
pub mod parser;

use std::fmt;
use std::fs;
use std::path::Path;

use emit::{check_bundle, emit_all, write_bundle, DriftReport, EmitBundle, EmitContext};
use ir::{validate_schema, IrError, Schema};
use parser::{parse_pt, ParseError};

#[derive(Debug)]
pub enum CompileError {
    Io(std::io::Error),
    Parse(ParseError),
    Ir(IrError),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Io(e) => write!(f, "I/O error: {e}"),
            CompileError::Parse(e) => write!(f, "{e}"),
            CompileError::Ir(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CompileError {}

impl From<std::io::Error> for CompileError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<ParseError> for CompileError {
    fn from(e: ParseError) -> Self {
        Self::Parse(e)
    }
}

impl From<IrError> for CompileError {
    fn from(e: IrError) -> Self {
        Self::Ir(e)
    }
}

/// Parse and validate `.pt` source text into a verified `Schema`.
pub fn compile_str(src: &str) -> Result<Schema, CompileError> {
    let schema = parse_pt(src)?;
    validate_schema(&schema)?;
    Ok(schema)
}

/// Emit all target artifacts from `schema_path` into `out_dir`.
pub fn emit_to_dir(schema_path: &Path, out_dir: &Path) -> Result<EmitBundle, CompileError> {
    let src = fs::read_to_string(schema_path)?;
    let schema = compile_str(&src)?;
    let source_label = schema_path.display().to_string();
    let out_label = out_dir.display().to_string();
    let ctx = EmitContext::new(&source_label, src.as_bytes(), &out_label);
    let bundle = emit_all(&schema, &ctx);
    write_bundle(out_dir, &bundle)?;
    Ok(bundle)
}

/// Check that `out_dir` matches a fresh deterministic emit of `schema_path`.
pub fn check_dir(schema_path: &Path, out_dir: &Path) -> Result<DriftReport, CompileError> {
    let src = fs::read_to_string(schema_path)?;
    let schema = compile_str(&src)?;
    let source_label = schema_path.display().to_string();
    let out_label = out_dir.display().to_string();
    let ctx = EmitContext::new(&source_label, src.as_bytes(), &out_label);
    let bundle = emit_all(&schema, &ctx);
    Ok(check_bundle(out_dir, &bundle))
}
