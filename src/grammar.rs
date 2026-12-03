//! Compact, low-token `.pt` grammar reference printed by `platonic grammar`.

pub const GRAMMAR_REF: &str = r#"platonic-types (.pt) Grammar Reference

TOP-LEVEL DECLARATIONS
  enum <PascalName> { <variant1> <variant2> ... }
  record <PascalName> [@table("<sql_table>")] { <fields...> }
  union <PascalName> { <VariantName> { <fields...> } ... }

COMMENTS & SEPARATORS
  Line comments start with `//` or `#`.
  Fields and variants may be separated by newlines or commas.

FIELDS
  <snake_name>[?]: <type> [<decorators...>]
  `?` marks an optional field (`Option<T>` in Rust, `T | undefined` in TS, nullable in SQL).

SCALAR & CONTAINER TYPES
  string                unbounded UTF-8 string
  string(1..=4000)      length bounds (Unicode scalar chars): `min..=max`, `<= max`, or `>= min`
  email(<= 254)         email syntax check + optional length bounds
  iso8601               ISO-8601 timestamp/date string (e.g. `2026-12-02T14:30:00Z`)
  int                   64-bit integer; supports `(min..=max)`, `(<= max)`, `(>= min)`
  bool                  boolean
  list<T>               homogeneous array of T (stored as JSON TEXT in @table SQL)
  <TypeName>            reference to another enum, record, or union in the same .pt file

FIELD DECORATORS
  @trim                 strip leading/trailing whitespace before bounds & serialization
  @wire("<key>")        primary JSON wire key (default: field name)
  @alias("<key>")       fallback legacy JSON wire key (repeatable; @wire wins if both set)

CLI COMMANDS
  platonic emit <schema.pt> --out <dir>   Generate rust/, ts/, sql/, and vectors/
  platonic check <schema.pt> --out <dir>  Exit non-zero if any generated file drifted
  platonic grammar                        Print this reference
"#;
