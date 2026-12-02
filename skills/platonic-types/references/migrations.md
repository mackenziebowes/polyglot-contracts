# Evolving `@table` Contracts & Authoring SQL Migrations

`platonic-types` emits the **canonical current state** (`sql/schema.sql`), never blind `ALTER TABLE` guesses—because changing a column name in `.pt` cannot tell a stateless compiler whether you meant *"rename and keep rows"* or *"drop old and create empty"*.

When evolving an existing `@table("...")` record:

1. **Edit `.pt` and re-emit:**
   ```bash
   platonic emit contracts/schema.pt --out generated
   git diff generated/sql/schema.sql
   ```
2. **Determine migration intent from the `schema.sql` diff:**
   - **Additive nullable column (`field?: T`):**
     ```sql
     ALTER TABLE leads ADD COLUMN company TEXT CHECK (company IS NULL OR (length(company) <= 128));
     ```
   - **Rename preserving existing rows:**
     ```sql
     ALTER TABLE leads RENAME COLUMN old_name TO new_name;
     ```
   - **Tightening/changing `CHECK` constraints or `NOT NULL` in SQLite/D1:**
     Use SQLite's standard 4-step table rebuild inside a transaction (or D1 batch):
     1. `CREATE TABLE leads_next (...);` (exact definition from `generated/sql/schema.sql`)
     2. `INSERT INTO leads_next (...) SELECT ... FROM leads;` (with explicit backfill/defaults)
     3. `DROP TABLE leads;`
     4. `ALTER TABLE leads_next RENAME TO leads;`
3. **Author an idempotent dated migration:**
   Save as `migrations/YYYY-MM-DD-<slug>.sql` and add a parity test verifying that applying `migrations/*.sql` in order yields columns and constraints matching `generated/sql/schema.sql`.
4. **Verify drift gate:**
   Run `platonic check contracts/schema.pt --out generated` before finishing.
