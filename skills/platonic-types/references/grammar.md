# `.pt` Grammar & Diagnostics Reference

`.pt` models **finite, acyclic, first-order algebraic data types (ADTs)**—records, enums, and tagged unions—with zero generics, no inheritance, and no embedded arbitrary expressions.

## Top-Level Declarations

```text
enum <PascalName> {
  <variant1>
  <variant2>
}

record <PascalName> [@table("<sql_table>")] {
  <field_name>[?]: <type> [<decorators...>]
}

union <PascalName> {
  <VariantName> { <fields...> }
  <UnitVariant> {}
}
```

- Line comments start with `//` or `#`.
- Commas between variants or fields are optional (newlines or commas work).
- `?` marks an optional field (`Option<T>` in Rust, `T | undefined` in TypeScript, nullable column in SQL).

## Scalar & Container Types

| Type | Constraints | Notes |
|---|---|---|
| `string` | `(min..=max)`, `(<= max)`, `(>= min)` | Length counts Unicode scalar chars (after `@trim` if set). |
| `email` | `(min..=max)`, `(<= max)`, `(>= min)` | Checks non-whitespace, single `@`, non-empty local/domain with `.`. |
| `iso8601` | — | Accepts `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM:SS(.fff)?(Z\|±HH:MM)`. |
| `int` | `(min..=max)`, `(<= max)`, `(>= min)` | Signed 64-bit integer (`i64` in Rust, integer `number` in TS). |
| `bool` | — | Boolean (`0`/`1` `CHECK` in SQLite). |
| `list<T>` | — | Homogeneous array of `T`; stored as `TEXT CHECK (json_valid(col))` in SQLite. |
| `<TypeName>` | — | Another `enum`, `record`, or `union` in the same `.pt` file (must be acyclic). |

## Field Decorators

- `@trim` — Trim leading/trailing whitespace *before* checking length/email/iso8601 bounds or returning the parsed string.
- `@wire("<key>")` — Primary JSON wire key when it differs from the `snake_case` field name (e.g., `published_at?: iso8601 @wire("publishedAt")`).
- `@alias("<key>")` — Legacy fallback JSON wire key (repeatable). `@wire` / primary always wins when both primary and alias are present and non-null.

## Complete Example

```text
enum LeadKind {
  consult
  support
  partnership
}

record LeadInput @table("leads") {
  kind:    LeadKind
  email:   email(<= 254) @trim
  message: string(1..=4000) @trim
  page?:   string(<= 512) @trim
}

record BeaconHit @table("beacon_hits") {
  path:          string(1..=1024) @trim
  published_at?: iso8601 @wire("publishedAt") @alias("published") @trim
  referrer?:     string(<= 2048) @trim
}

union DeliveryState {
  Pending { queued_at: iso8601 }
  Sent    { message_id: string(1..=128) }
  Failed  { reason: string(1..=512), retryable: bool }
}
```

## Common Mistakes & Fixes

| Mistake | Fix |
|---|---|
| `@not_empty` or `@required` | Non-`?` fields are already required; use `string(1..=N) @trim` to reject empty/whitespace strings. |
| `string(10..=5)` | Lower bound must be `<=` upper bound. |
| Duplicate `@wire` / `@alias` keys | Every field's primary wire key and `@alias` strings in one record/variant must be unique. |
| Recursive record (`Node { next?: Node }`) | Cycles are rejected—`.pt` contracts are strictly finite and acyclic. |
| Adding `@table` to a `union` | Only `record` supports `@table("...")`; store a `union` inside a `@table` record field (emitted as `TEXT CHECK (json_valid(...))`). |
