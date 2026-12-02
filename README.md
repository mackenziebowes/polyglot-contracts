# polyglot-contracts

An Antigravity plugin that prevents silent cross-language and cross-runtime schema drift across JS, TypeScript, Rust, and SQL DDL — and lays the hexagonal foundation for automated schema codegen (`platonic-types`).

## Why it exists

In multi-runtime repositories (browser beacon JS, Rust/WASM Workers, SQLite/D1 SQL, TypeScript sites, and CLIs), unit tests on each side of a boundary pass happily even when the seam between them breaks:

- Browser assets emit `hit.published` while backend structs parse `body["publishedAt"]` and SQL stores `published_at`.
- Form validation limits, enum constraints, HTTP status codes, and `CHECK (...)` constraints drift silently across `schema.sql`, `migrations/*.sql`, Rust handlers, and TypeScript ports.

## Bundled skills

All three skills live in `skills/` so they load via progressive disclosure only when working across runtime boundaries, Rust service structure, or `.pt` contracts (rather than as always-on rules):

- **`polyglot-contracts`** (`skills/polyglot-contracts/SKILL.md`): Pure domain parsers, cross-layer contract tests (wire/beacon tests + Form -> Worker -> DDL parity tests), and boundary hygiene checklists (trim at ingestion, fallback precedence, honest HTTP error mapping, DDL/migration parity).
- **`rust-project-setup`** (`skills/rust-project-setup/SKILL.md`): Hexagonal Rust layout (domain core -> port traits -> edge adapters), explicit state machines & discriminated unions, uniform CORS/error response envelopes, and schema/migration discipline.
- **`platonic-types`** (`skills/platonic-types/SKILL.md`): Author, compile, and drift-gate `.pt` contracts using the `platonic` CLI (`~/dev/products/mbsi/platonic-types`) with progressive-disclosure references for grammar, targets, and SQL migrations.

## Installation

This repository is symlinked into Antigravity's global plugins directory:

```bash
ln -s ~/dev/products/mbsi/polyglot-contracts ~/.gemini/config/plugins/polyglot-contracts
```

And the companion compiler binary lives at `~/dev/products/mbsi/platonic-types` (installed as `~/.local/bin/platonic`).
