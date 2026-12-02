# Generated Targets & Integration Guide

Running `platonic emit <schema.pt> --out <dir>` produces 4 files under `<dir>`:

| File | Contents | Key Exports / Usage |
|---|---|---|
| `rust/mod.rs` | Pure-`std` Rust types, `ValidationError`, JSON parser, `parse_<name>(&str)` | Zero external crate dependencies; works offline in `cargo test` and WASM Workers. |
| `ts/contracts.ts` | TypeScript interfaces, `{ tag: "..." }` unions, `ParseResult<T>`, `parse<Name>(unknown)` | Pure runtime type guards matching Rust validation & `@trim`/`@alias` rules. |
| `sql/schema.sql` | `CREATE TABLE IF NOT EXISTS` for `@table("...")` records | `CHECK (...)` constraints for lengths, enums, ints, booleans; `TEXT CHECK (json_valid(...))` for nested ADTs and `list<T>`. |
| `vectors/golden.json` | Deterministic valid & invalid JSON test cases (`cases[]`) | Shared boundary proofs (`valid_trim_*`, `valid_alias_*`, `valid_exact_max_len_*`, `invalid_above_max_len_*`, `invalid_whitespace_only_*`, etc.). |

## Wiring Rust (`rust/mod.rs`)

Include directly as a module or via `include!`:

```rust
#[allow(dead_code)]
pub mod contracts {
    include!("../generated/rust/mod.rs");
}
```

- `contracts::parse_lead_input(body_str)` returns `Result<LeadInput, ValidationError>`.
- On `Err(err)`, map cleanly to HTTP `400 Bad Request` (`invalid`), never `500`/`503`.
- An embedded `#[cfg(test)] mod platonic_parity_tests` verifies the embedded `SOURCE_SHA256` matches the `.pt` source header.

## Wiring TypeScript (`ts/contracts.ts`)

```ts
import { parseLeadInput, type LeadInput, type ParseResult } from "../generated/ts/contracts";

const parsed: ParseResult<LeadInput> = parseLeadInput(payload);
if (!parsed.ok) {
  // parsed.code === "invalid", parsed.field, parsed.message
}
```

## Executing `vectors/golden.json` in Both Suites

Each element in `vectors/golden.json` -> `cases[]` has the shape:

```json
{
  "target": "LeadInput",
  "name": "invalid_whitespace_only_message",
  "valid": false,
  "error_field": "message",
  "input": { "kind": "consult", "email": "user@example.com", "message": "   " }
}
```

- **In `bun test`:** Import `golden` from `vectors/golden.json`, dispatch on `c.target` (`parseLeadInput`, `parseBeaconHit`, ...), assert `res.ok === c.valid`, and when `!c.valid && c.error_field` assert `res.field === c.error_field`.
- **In `cargo test`:** Parse `vectors/golden.json` via `JsonValue::parse`, dispatch on `target` (`parse_lead_input_value`, ...), and assert `res.is_ok() == valid` and `err.field == error_field`.
- **For raw vanilla JS assets** (e.g., browser beacon `visit.js`): execute the raw asset inside a lightweight DOM/`fetch` stub and pass the captured JSON payload into `parseBeaconHit` / `parse_beacon_hit` to prove the producer matches the contract.
