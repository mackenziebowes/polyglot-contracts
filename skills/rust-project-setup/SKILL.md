---
name: rust-project-setup
description: Hexagonal Rust project hygiene for polyglot repositories, Cloudflare Workers (WASM), and CLIs. Use when scaffolding a new Rust crate/service, refactoring tightly coupled handler code, adding database migrations, or standardizing HTTP error/CORS responses.
---

# Rust Project Setup (Hexagonal & Polyglot Hygiene)

Structure Rust services—especially Cloudflare Workers (WASM) and CLIs that sit inside multi-runtime repos—so domain rules are fast to test offline and edge adapters remain thin and replaceable.

## 1. Hexagonal Layout

Separate the crate into three clear layers:

1. **Domain core (`src/domain/`, `src/types/`, `src/<feature>/parse.rs`)**:
   - Pure Rust types, invariants, normalization, and state transitions.
   - Zero dependency on `worker::*`, `axum`, `wasm_bindgen`, `sqlx`, or D1/HTTP SDKs.
   - Must compile and pass `cargo test` natively on the host without `workerd`, Docker, or network access.
2. **Port traits (`src/ports.rs` or per-feature port traits)**:
   - Explicit traits defining what the core needs from the outside world (storage, clock, ID generation, outbound HTTP, email/queue dispatch).
   - Keep port inputs/outputs in domain types, not raw SQL rows or framework request structs.
3. **Edge adapters (`src/adapters/`, `src/worker.rs`, `src/cli.rs`)**:
   - Thin translation layers mapping incoming HTTP/CLI/env bindings into domain inputs, calling the core/ports, and formatting HTTP/exit responses.

## 2. Explicit State Machines & Discriminated Unions

Model states, outcomes, and command variants with Rust `enum`s rather than ad-hoc booleans or loosely coupled `Option<T>` fields:

- Make impossible states unrepresentable at compile time (e.g., `enum DeliveryState { Pending { queued_at }, Sent { message_id }, Failed { reason, retryable } }` instead of `sent: bool, error: Option<String>, message_id: Option<String>`).
- Model validation and domain errors with structured `enum` variants so edge adapters map them deterministically to HTTP status codes (`400`, `404`, `429`, `503`).

## 3. Uniform CORS & Error Envelopes

Route **every** JSON success and error response through a single response builder module:

- Attach shared CORS headers (`Access-Control-Allow-Origin`, `Access-Control-Allow-Methods`, `Access-Control-Allow-Headers`, `Vary`) in one place—including `OPTIONS` preflight and all error paths (`400`, `404`, `429`, `500`, `503`).
- Use one consistent JSON error envelope (e.g., `{ "error": { "code": "invalid_input", "message": "..." } }`) so frontend ports never have to guess response shapes on failure.
- Never collapse `400` validation rejections into `500`/`503` service-unavailable codes.

## 4. Schema & Migration Discipline

When the crate owns SQLite/D1 tables:

- Maintain a canonical `schema.sql` representing the current full schema.
- Pair every schema change with an idempotent dated migration file (`migrations/YYYY-MM-DD-<slug>.sql`).
- Keep SQL column names, `CHECK (...)` constraints, and `INSERT`/`SELECT` projections tested against the pure domain types so `schema.sql`, migrations, and Rust queries stay aligned.
