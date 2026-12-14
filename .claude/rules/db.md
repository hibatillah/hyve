---
paths:
  - "apps/web/src/lib/db/**"
  - "apps/web/drizzle/**"
  - "apps/web/drizzle.config.ts"
---

# Database and migrations

- Every library table has `user_id` and is reached through a composite `(id, user_id)` foreign key, so one user's rows can never point at another's. Keep that pattern for new tables.
- Change `src/lib/db/schema/`, then `bun run db:generate`. Drizzle cannot express some things; append them to the generated SQL file: triggers (`folder_depth_check` in 0005), `ON DELETE SET NULL ("folder_id")` (0002), partial indexes it got wrong.
- Never edit a migration that has been applied; add a new one. Migrations are applied to Bib's Neon database, so a wrong one cannot simply be rolled back.
- Better Auth tables come only from `bun run auth:generate`, never by hand.
- Before calling a migration done, check:
  - the SQL matches the schema change, and nothing is dropped or renamed without saying why;
  - `ON DELETE` follows the plan: items move to Inbox, never get deleted with a folder;
  - new columns on existing tables have a default or are nullable, so the migration runs on filled tables;
  - `bun run test:integration` passes (it migrates a fresh `hyve_test` from zero).
