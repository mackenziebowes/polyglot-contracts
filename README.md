# polyglot-contracts

**Types, once, regardless of language.** Define your data contracts once in a centralized `.pt` algebraic data type (ADT) and translate them deterministically into every runtime you ship - Rust, TypeScript, SQLite/D1 DDL, and golden JSON test vectors today, with new target languages added without rewriting the contract.

Ships the zero-dependency **`platonic`** CLI compiler alongside three progressive-disclosure agent skills for Antigravity, Claude Code, and open Agent Skills harnesses. MIT licensed.

## Why a centralized ADT beats cross-layer drift

In multi-runtime repositories, unit tests on each side of a seam pass happily while the seam itself breaks:

- A browser script emits `hit.published` while a backend struct parses `body["publishedAt"]` and SQL stores `published_at`.
- String trimming, legacy alias precedence, length bounds, enum sets, and `CHECK (...)` constraints drift across `schema.sql`, migrations, handlers, and frontend forms.

Writing validators separately in every language scales the drift with every target you add. Centralizing the canonical `.pt` ADT lets one source translate identically to every target.

## What `platonic` translates today

From one `.pt` contract file, `platonic emit` deterministically generates four synchronized outputs and enforces zero manual edits with `platonic check`:

1. **`rust/mod.rs`** - Pure `std` Rust structs/enums, `ValidationError`, self-contained JSON parser + `parse_<record>(json: &str)` enforcing `@wire`, `@alias` precedence, `@trim`, and bounds, plus an embedded `#[cfg(test)]` parity suite.
2. **`ts/contracts.ts`** - TypeScript interfaces, `{ tag: "..." }` discriminated unions, `ParseResult<T>`, and runtime `parse<Record>(input: unknown)` guards with identical normalization and validation semantics.
3. **`sql/schema.sql`** - SQLite/D1 `CREATE TABLE IF NOT EXISTS` statements for `@table("...")` records, `CHECK (...)` constraints, and `TEXT CHECK (json_valid(...))` columns for nested ADTs or lists.
4. **`vectors/golden.json`** - Shared valid and invalid boundary JSON test vectors (exact max lengths, `max + 1`, `min - 1`, whitespace-only `@trim`, `@alias` fallback vs. primary precedence, invalid enum/email/iso8601).

## Install the CLI (`platonic`)

```bash
cargo install --git https://github.com/mackenziebowes/polyglot-contracts --locked
```

Quickstart:

```bash
# Print the compact .pt grammar reference (<3,200 chars / <800 tokens)
platonic grammar

# Emit Rust, TypeScript, SQL, and golden vectors from a .pt contract
platonic emit examples/kokumi.pt --out ./generated

# Verify zero drift or manual edits in generated artifacts (exits non-zero on drift)
platonic check examples/kokumi.pt --out ./generated
```

## Install the plugin & skills

Three skills live in `skills/` so agents load them only when working with `.pt` contracts, runtime boundaries, or Rust service layout:

- **`platonic-types`** (`skills/platonic-types/SKILL.md`) - Author, compile, and drift-gate centralized `.pt` contracts with `platonic`, plus progressive-disclosure references for grammar, target wiring, and SQL migrations.
- **`polyglot-contracts`** (`skills/polyglot-contracts/SKILL.md`) - Pure domain parsers, cross-layer contract tests (wire/beacon tests + Form -> Worker -> DDL parity tests), and boundary hygiene checklists.
- **`rust-project-setup`** (`skills/rust-project-setup/SKILL.md`) - Hexagonal Rust layout (domain core -> port traits -> edge adapters), explicit state machines & discriminated unions, uniform CORS/error envelopes, and schema/migration discipline.

### Claude Code

```text
/plugin marketplace add mackenziebowes/polyglot-contracts
/plugin install polyglot-contracts@polyglot-contracts
```

### Antigravity

Clone or symlink this repository into `~/.gemini/config/plugins/polyglot-contracts`.
