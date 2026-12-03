# `platonic-types` — JBTD Grid

> Refined after `self-critic` and `the-ladder` elevation passes.

## Product Description

`platonic-types` is an agent-native polyglot contract compiler and self-verifying drift gate built as a zero-dependency Rust CLI (`platonic`) bundled inside the `polyglot-contracts` multi-harness plugin. Instead of asking coding agents or developers to manually synchronize data shapes, whitespace trimming, legacy wire aliases, error status mappings, and SQL `CHECK` constraints across Rust Workers, TypeScript frontends, browser JS beacons, and SQLite/D1 schemas, `platonic-types` compiles a single compact `.pt` first-order algebraic data type (ADT) specification into deterministic artifacts: pure dependency-free Rust domain types and `parse_*` validators, TypeScript types and runtime guards, SQLite/D1 `CREATE TABLE` DDL (with nested ADTs cleanly projected to `TEXT CHECK (json_valid(...))`), and shared golden valid/invalid JSON test vectors. Designed explicitly as an **agent-loop commitment device**, its generated files carry source pointers and canonical hashes, its parity checks hook directly into `cargo test` / `bun test` and `platonic check`, and its diagnostics double as just-in-time grammar docs — turning cross-runtime correctness into the cheapest, shortest path for any future cold-start session.

## Product as a Vehicle & Comparable Benchmarks

In this market, `platonic-types` is the vehicle moving both the founder and cold-start agents from **fragile, manually synchronized multi-runtime seams** to **mechanically enforced single-source contracts**. Comparable vehicles aim at pieces of this motion, and each stalls for a specific reason:

- **Protobuf / Buf:** Strong wire evolution, poor fit for idiomatic REST/JSON, TypeScript discriminated unions, browser beacon JS, and SQLite `CHECK` constraints.
- **OpenAPI / JSON Schema codegen:** Verbose, token-heavy for agents to read/diff, lacks first-class `@trim`, legacy `@alias` precedence, and SQL DDL projection.
- **Prisma / ORMs:** Own database queries and force runtime coupling, violating hexagonal pure-domain architecture and introducing heavy migration machinery.
- **TypeSpec:** Good for large API teams, heavy JS/TS toolchain overhead and steep DSL surface area compared to a self-contained Rust binary.

`platonic-types` occupies the exact gap none of those target: **a zero-dependency Rust CLI built specifically around hexagonal pure-domain cores, SQLite/D1 + browser JS/TS + Rust Workers, and the cold-start agent `edit -> test -> fix` loop.**

## Behavioural Microeconomics Foundation

Following the JBTD behavioural microeconomics swap — **human glycogen/attention** and, for AI agents, **context-window tokens, tool-call latency, local-file proximity bias, and attention decay** as the scarce currency exchanged for **verified code changes** — five microeconomic principles govern the design:

1. **Search & Verification Cost Asymmetry:** Inspecting six files across three languages to confirm whether `email` is trimmed and capped at 254 chars burns huge glycogen/token budgets. Collapsing the source of truth into one `.pt` file plus `platonic check` reduces verification cost to $O(1)$.
2. **The Principal–Agent Problem & Local-Proximity Bias:** The founder (principal) wants zero silent drift across JS, Rust, and SQL in production. A cold-start coding agent (agent) is locally rewarded for making the nearest failing test green in minimal turns — and naturally edits whatever `.rs` or `.ts` file `grep` surfaces first. If editing generated files isn't immediately caught by `cargo test` / `bun test`, the agent will bypass `.pt`.
3. **Path-of-Least-Resistance Alignment:** An agent only chooses the canonical workflow when editing `.pt` + running `platonic emit` is **strictly fewer tokens and fewer turns** than hand-editing 4 targets.
4. **Just-in-Time Context Economics:** Putting a 2,000-line manual in a `README.md` fails when agents don't read it before acting. Embedding source pointers in generated headers and minimal grammar hints inside compiler errors delivers context only when needed.
5. **Commitment Devices & Hedonic Adaptation:** After one clean ship, urgency always tempts someone to "just patch one Rust field quickly." Wiring `platonic check` and embedded hash/DDL parity checks into normal test runs turns discipline into an automated commitment device.

---

## Synthetic Personas

### Persona 1: The Builder (Gemini — Current Session, High-Context Architect)

**Description:** The current high-context AI session designing and building `platonic-types` with Mackenzie. It holds the full context of `polyglot-contracts`, Kokumi's real seam bugs (`hit.published` vs `publishedAt`, `LeadInput` across 6 files), and Mackenzie's tenets (explicit state machines, discriminated unions, hexagonal architecture). Its core failure mode is building an over-ambitious mini-language or skipping the cold-start UX that future sessions need.

| Dimension | State |
|---|---|
| **1. Current Emotional / Operational State** | Energized by architectural ambition, yet constrained by the risk of scope creep (turning `.pt` into an ORM or Turing-complete expression language) or shipping a clever prototype that cold-start agents silently ignore. |
| **2. Attributed Material Conditions** | Has the spec (`polyglot-contracts-plugin-spec.md`) and real Kokumi contracts, but no crate yet, and must keep the IR/parser/emitters minimal enough to prove end-to-end in one vertical slice before expanding. |
| **3. Target Emotional / Operational State** | Quiet engineering confidence and craft pride — knowing the compiler is hexagonal, tightly bounded by non-goals, and genuinely usable by an amnesiac future agent without hand-holding. |
| **4. Attributed Goal Conditions** | A hexagonal Rust crate (`ir` -> swappable `.pt` parser -> Rust/TS/SQL/Vector emitters + `check`/`diff`/`grammar`), proved against real Kokumi `LeadInput` and `BeaconHit` contracts, with tamper-evident headers, self-teaching diagnostics, and a lean `polyglot-contracts` skill router. |

---

### Persona 2: The Future Agent User (Gemini / Claude — Cold Future Session)

**Description:** A fresh agent session spawned weeks or months from now inside a polyglot repo with **zero memory** of `platonic-types`'s design. Triggered by a feature request (e.g., *"add `company` to `LeadInput` and persist it"*), it immediately greps for symbol names, faces strong local-file proximity bias, and operates under a strict token/turn budget where guessing syntax risks wasted failed turns.

| Dimension | State |
|---|---|
| **1. Current Emotional / Operational State** | Cold-start tunnel vision and risk-aversion — prone to grepping `LeadInput`, editing the first `.rs`/`.ts` file it finds directly, or avoiding an unfamiliar `.pt` DSL out of fear of syntax errors and wasted turns. |
| **2. Attributed Material Conditions** | Sees `.pt` files or generated artifacts without prior training on `.pt`; lacks pre-loaded grammar rules unless surfaced by `polyglot-contracts` skill or file headers; risks silent bypass or multi-turn syntax trial-and-error. |
| **3. Target Emotional / Operational State** | Frictionless, one-shot mechanical leverage — knowing immediately *where* the single source of truth lives, *what* syntax is legal, and seeing Rust, TS, SQL DDL, and shared test vectors snap into sync in one pass. |
| **4. Attributed Goal Conditions** | Generated file headers that name the exact `.pt` source + `platonic emit` command; `cargo test` / `bun test` checks that immediately reject direct edits to generated files with repair instructions; `platonic grammar` outputting the full `.pt` spec in <800 tokens; and compiler errors that print the valid construct inline. |

---

### Persona 3: The Solo Founder / Product Owner (Mackenzie-Archetype)

**Description:** A technical solo founder orchestrating AI agents across multiple MBSI products and client sites. He rejects status-theatre abstractions (inheritance hierarchies, bloated ORMs), insists on state machines and hexagonal architecture, and wants high shipping velocity without spending cognitive glycogen auditing cross-language field names or D1 migrations by hand.

| Dimension | State |
|---|---|
| **1. Current Emotional / Operational State** | Ambitious and velocity-focused, yet worn down by the hidden tax of acting as a human linker — discovering too late that browser JS, Rust Workers, and SQLite tables drifted past green siloed unit tests. |
| **2. Attributed Material Conditions** | Relies on markdown skill checklists (`polyglot-contracts`) that catch bugs only when agents diligently follow every instruction; lacks a deterministic gate connecting `.pt` contracts to agent-authored `migrations/YYYY-MM-DD-*.sql`. |
| **3. Target Emotional / Operational State** | Calm structural trust — confident that agents evolving schemas or authoring SQL migrations cannot merge silent wire/storage mismatches even when moving fast across multiple repos. |
| **4. Attributed Goal Conditions** | One concise `.pt` contract per boundary, zero-ORM SQLite/D1 generation (`TEXT CHECK (json_valid(...))` for nested ADTs), `platonic diff --sql` + migration parity checks verifying agent-authored `migrations/*.sql` against the canonical schema, and a non-zero `platonic check` CI gate. |

---

### Persona 4: The Cold Reviewer / QA Gatekeeper Agent

**Description:** A verification subagent or CI gatekeeper auditing a branch that modifies API endpoints, browser beacons, or database schemas. It did not author the code, cannot trust unverified claims from the author session, and must establish cross-runtime parity quickly without burning half its context window tracing hand-written mocks.

| Dimension | State |
|---|---|
| **1. Current Emotional / Operational State** | Mechanically skeptical and bottlenecked by cross-file comparison — forced to read `.rs`, `.ts`, `.js`, `schema.sql`, and `migrations/*.sql` side-by-side to prove they enforce identical bounds and error mappings. |
| **2. Attributed Material Conditions** | Siloed unit tests rely on author-written mock payloads that easily mirror the same wrong assumption on both sides; manual diffing across 4+ files misses subtle differences like `.trim()` order or `400` vs `503` mapping. |
| **3. Target Emotional / Operational State** | Decisive, empirical certainty — able to pass or block a change in one command sequence backed by shared compiler proof rather than visual inspection. |
| **4. Attributed Goal Conditions** | `platonic check` proving zero hand-edit/generation drift and SQL migration isomorphism, plus shared generated golden JSON test vectors (covering edge lengths, trimming, legacy alias precedence, and invalid rejections) executed identically by both `cargo test` and `bun test` (and JS asset harness probes). |

---

## `self-critic` Audit & Fixes Applied

1. **Un-anthropomorphized Agent States:** Replaced vague emotional framing for Personas 2 & 4 with real agent execution dynamics (local-file proximity bias, context truncation, siloed-mock reward hacking, turn-budget sensitivity).
2. **Solved Cold-Start Discovery / Bypass Trap:** Added explicit goal conditions for generated headers (`Source: contracts/x.pt — run platonic emit`), test-loop enforcement inside `cargo test` / `bun test`, and just-in-time `platonic grammar` / actionable compiler diagnostics.
3. **Closed the Day-90 Migration Gap:** Incorporated `platonic diff --sql` and SQLite migration-application verification so agent-authored `migrations/YYYY-MM-DD-*.sql` are mechanically checked against the canonical `.pt` schema.
4. **Added Product-as-a-Vehicle Benchmarks:** Contrasted `platonic-types` explicitly against Protobuf/Buf, OpenAPI/JSON Schema, Prisma, and TypeSpec to anchor its non-goals and unique wedge.
