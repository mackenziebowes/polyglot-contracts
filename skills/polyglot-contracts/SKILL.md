---
name: polyglot-contracts
description: Cross-language and cross-runtime contract discipline for repositories spanning multiple runtimes, wire formats, or databases (e.g., browser JS, TypeScript, Rust/WASM Workers, CLIs, and SQL DDL). Use whenever a task adds or changes an API endpoint, form payload, event/beacon schema, serialization format, or database table/migration.
---

# Polyglot Contracts

Siloed unit tests pass even when the seam between runtimes is broken (for example, `hit.published` emitted by browser JS while Rust reads `body["publishedAt"]` and SQL stores `published_at`). Whenever a change crosses a runtime, serialization, or database boundary, enforce the three rules below.

> If the repository already contains `.pt` contract files (or you are generating a new multi-runtime contract from scratch), also load the **`platonic-types`** skill so codegen and `platonic check` stay authoritative.

## 1. Pure Domain Parsers at the Center

Keep request validation, string normalization, length bounds, and enum/union parsing in pure, dependency-free domain modules decoupled from HTTP, WASM, D1, or DOM SDKs:

- **Rust**: Put pure structs, enums, and `parse_*` / `validate_*` functions in `src/domain/` or `src/<feature>/parse.rs` with zero `worker`, `web_sys`, or database dependencies so `cargo test` verifies every edge case offline in milliseconds.
- **TypeScript**: Put shared payload shapes, type guards, and form normalizers in pure domain modules (e.g., `site/src/domain/form.ts`) decoupled from `fetch`, Astro/React components, or `window` globals so `bun test` runs them directly.

## 2. Cross-Layer Contract Tests (Never Trust Siloed Mocks)

Whenever two runtimes share a wire format or database table, write at least one contract test that exercises or verifies **both sides together** rather than asserting against hand-written mock payloads on each side:

### Pattern A: Wire / Beacon Producer -> Backend Parser Test
Execute the actual browser/client producer asset inside a lightweight DOM/`fetch` stub across:
1. A fully populated page/input.
2. Fallback metadata/aliases.
3. Blank / missing / whitespace-only inputs.

Assert that the exact serialized JSON keys, nesting, and types emitted on the wire match what the backend deserializer (`src/types/*.rs`, Zod/TS validator, etc.) reads.

### Pattern B: Form -> Worker / API -> SQL DDL Parity Test
Write an automated parity test checking that:
- `schema.sql`
- `migrations/*.sql`
- Backend `INSERT` statements and domain validator rules
- Frontend port interfaces and form definitions

all agree on:
- Route path and HTTP method
- Required vs. optional keys and exact field names
- Length limits (e.g., `email <= 254`, `message 1..=4000`)
- Enum variants / SQL `CHECK (...)` constraints
- HTTP status code mapping

## 3. Boundary Hygiene Checklist

Apply these four checks on every boundary change:

1. **Trim at ingestion**: Normalize whitespace (`content.trim()` / `.trim()`) before empty-string fallback checks, length bounds, or serialization.
2. **Explicit fallback precedence**: When supporting a legacy alias (e.g., `kokumi:publishedAt || kokumi:published`), test *both* the fallback path (only legacy present) and precedence (both present -> primary wins).
3. **Honest HTTP error mapping**: Map client validation rejections (`400 Bad Request`) to an `invalid` / field-error outcome — never lump `400` into `503`/`429` `unavailable` retry messaging. Keep UI error copy distinct for wired endpoints vs. unwired/stubbed endpoints.
4. **DDL <-> Migration parity**: Every edit to `schema.sql` must have a corresponding idempotent `migrations/YYYY-MM-DD-*.sql` script, verified together in tests.

## 4. Done Checklist

Before reporting a cross-boundary change as complete:
- [ ] Validation and parsing live in pure domain modules tested offline (`cargo test` / `bun test`).
- [ ] At least one cross-layer contract test asserts producer, backend parser, and SQL DDL agree on keys, constraints, and status codes.
- [ ] Whitespace trimming, legacy alias precedence, and `400` vs `429`/`503` error mapping are explicitly tested.
- [ ] `schema.sql` and `migrations/*.sql` are in sync.
