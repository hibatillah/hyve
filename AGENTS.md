# AGENTS.md

Guidance for coding agents in this repository. The full design lives in the technical plan:
https://claude.ai/artifact/G8EjG2zH2WPwabbVmFbZyz (build order, data model, open questions).
This project's name in the Project Hub is **Hyve**.

## Commands

Bun ≥ 1.4.4 runs everything. Turborepo runs per-package tasks.

```bash
bun install
docker compose -f docker-compose.test.yml up -d   # Postgres with pgvector (port 5433) and MinIO
bun dev                  # all apps in dev mode
bun run build            # turbo run build
bun run lint             # oxlint, type-aware
bun fmt                  # Bun's formatter (settings in bunfig.toml); bun fmt --check in CI
bun check                # type check every project, once at the root (TS 7); never add a tsc script
bun run test             # unit tests (bun test) in every package
bun run test:e2e         # Playwright (from phase 2)
bun run db:generate      # drizzle-kit migration from the schema
bun run db:migrate       # apply migrations (uses DATABASE_URL_UNPOOLED, then DATABASE_URL)
bun run db:invite <email> [name]   # create an account; sign-up is closed
```

Integration tests: `bun run test:integration` in `apps/web` (needs the Docker Postgres; they drop and
recreate `hyve_test`). Set `TEST_DATABASE_URL` to use another database.

## Folder map

```
apps/web/                 Next.js 16 App Router (React Compiler, Cache Components)
  src/app/                routes; /api/auth/[...all] is Better Auth
  src/lib/                server code (Next.js has no server folder convention)
    db/                   Drizzle: client.ts, index.ts (pooled db), schema/, migrate.ts
    auth-config.ts        createAuth() factory, used by the app, scripts and tests
    auth.ts               the app's auth instance
  drizzle/                SQL migrations (generated, plus custom ones)
  scripts/                invite.ts, auth-schema-config.ts (for bun run auth:generate)
  tests/integration/      bun test against Docker Postgres
apps/extension/           Manifest V3 extension (build tool chosen in phase 2)
packages/contracts/       Zod schemas and normalizeUrl(), shared by web and extension
```

## Environment

Local variables live in `.env.local` at the repo root, never in `apps/web`. The web app's scripts
load it with `bun --env-file=../../.env.local`. Never run `vercel env pull` at the root: the
integration's Development `DATABASE_URL` points at the production branch.

## Hard rules

- Every app query filters by `user_id`, and every service function takes `userId` first.
- `normalizeUrl()` from `@hyve/contracts` is the only way to compare or store links.
- Files that must never reach the browser start with `import "server-only"`. Code that scripts or
  tests import directly (`auth-config.ts`, `db/client.ts`, `env-schema.ts`) must not import it.
- Tests ship in the same change as the code they cover.
- Better Auth tables are generated (`bun run auth:generate`), never hand-written.
- Check current docs and installed versions before using a library API; do not write from memory.
- Stop and ask Bib before paid services, before syncing more than about 20 real Instagram posts,
  and when the plan turns out to be wrong.

## Conventions

- Identifiers are explicit (`track_id`, not `tid`). One-line comments where possible.
- Path alias `@/` maps to `apps/web/src/`.
- React Compiler is on: avoid manual `useMemo` / `useCallback`.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from `apps/web`; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

<!-- END:nextjs-agent-rules -->
