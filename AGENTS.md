# AGENTS.md

Guidance for coding agents in this repository. The full design lives in the technical plan:
https://claude.ai/artifact/G8EjG2zH2WPwabbVmFbZyz (build order, data model, open questions).
This project's name in the Project Hub is **Hyve**.

## Commands

Run everything from the repo root; every script goes through Turborepo, so never `cd` into a
package. Bun ≥ 1.4.4.

```bash
bun install
bun run docker:up         # Postgres with pgvector (port 5433) and RustFS (S3, port 9000); docker:down, docker:logs
bun dev                   # every app; bun run dev:web for the web app only
bun run build             # build:web for one app
bun start                 # production server after a build; start:web for one app
bun run lint              # oxlint, type-aware; lint:fix to fix
bun run format            # Bun's formatter (bunfig.toml); format:check in CI
bun run typecheck         # bun check over every project (TS 7); never add a tsc script
bun run test              # unit tests in every package
bun run test:integration  # web integration tests against Docker Postgres (drops hyve_test)
HYVE_LIVE=1 bun --env-file=../../.env.local test tests/live   # in apps/web: real Gemini calls, never in CI
bun run test:e2e          # Playwright (from phase 2)
bun run db:generate       # drizzle-kit migration from the schema
bun run db:migrate        # apply migrations (DATABASE_URL_UNPOOLED, then DATABASE_URL)
bun run db:studio         # Drizzle Studio
bun run db:invite <email> [name]   # create an account; sign-up is closed
bun run auth:generate     # regenerate the Better Auth tables after changing auth plugins
```

A new package script that should run from the root gets a task in `turbo.json` and a root script
with `--filter=@hyve/<package>`. Root-only jobs use `//#<task>` tasks.

## Folder map

```
apps/web/ (@hyve/web)    Next.js 16 App Router (React Compiler, Cache Components)
  src/app/                routes; (app)/ is the signed-in library and Settings, /api/auth/[...all] is
                          Better Auth (also the OAuth provider for MCP), /api/mcp the MCP endpoint,
                          /api/v1/* the extension, import, sync, search and export routes,
                          /api/cron/vision-sweep the daily schedule; /consent, /privacy, /terms are public
  src/components/library/ library UI (sidebar, gallery, dialogs); src/components/ui/ is shadcn
  src/lib/                server code (Next.js has no server folder convention)
    actions/              Server Actions (*.actions.ts), each returning ActionResult
    data/                 server-only reads for pages (*.data.ts)
    services/             domain logic; every function takes (db or services, userId, ...):
                          folders (two levels), items, tags, describe (vision queue), search,
                          import (Instagram + sync queue), account (export, delete)
    ai/                   Gemma and gemini-embedding-001 clients behind VisionModel / Embedder types
    mcp/server.ts         the MCP tools; userId comes from the verified token, never from input
    db/                   Drizzle: client.ts, index.ts (pooled db), schema/, migrate.ts
    storage*.ts           S3 client for thumbnails (Neon Object Storage; RustFS in tests)
    link-preview.ts       page fetch (public-fetch.ts blocks private addresses) and thumbnail
    auth-config.ts        createAuth() factory, used by the app, scripts and tests
    auth.ts               the app's auth instance
  drizzle/                SQL migrations (generated, plus custom ones)
  scripts/                invite.ts, auth-schema-config.ts (for bun run auth:generate)
  tests/integration/      bun test against Docker Postgres and RustFS
apps/extension/ (@hyve/extension) Manifest V3 extension, bundled by build.ts (Bun.build) into dist/
  src/readers/            one site reader per platform, tested against fixtures/ with happy-dom
  src/background.ts       context menu, image download, thumbnail (OffscreenCanvas), API calls
  src/content/            content scripts: remember the right-clicked element, show the toast
  extension-key.txt       public key that pins the extension id (set it as EXTENSION_ID)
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
- Folders are two levels deep at most (a trigger in migration 0005 enforces it); members of a group
  are tags, not folders. One item sits in exactly one folder or in Inbox.
- Model calls go through describe.ts's queue and the daily embedding budget (ai_usage); never call
  the Gemini API straight from a route.
- Stop and ask Bib before paid services, before syncing more than about 20 real Instagram posts,
  and when the plan turns out to be wrong.

## Rules and subagents

- `.claude/rules/` holds path-scoped rules (db, services, extension, ui, mcp) that load when matching files are touched.
- `.claude/agents/`: `ui-verifier` (visual check of changed screens, read-only), `extension-reader-fixer` (repairs a broken site reader from a fresh fixture), `test-writer` (adds missing tests in the repo's patterns).

## Conventions

- UI comes from shadcn (base-nova style on Base UI, set up in `apps/web/components.json`). Add a
  component with `bunx shadcn@latest add <name>` in `apps/web`; never hand-write a button, input,
  card or similar. `@shadcn/lint` rules in oxlint flag raw colors and inline styles. The extension's
  in-page toast and folder menu are the only hand-written UI (plan, phase 2).

- Identifiers are explicit (`track_id`, not `tid`). One-line comments where possible.
- Path alias `@/` maps to `apps/web/src/`.
- React Compiler is on: avoid manual `useMemo` / `useCallback`.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may all differ from your training data. Read the relevant guide in `node_modules/next/dist/docs/` (resolved from `apps/web`; in monorepos the `next` package may not be visible from the repo root) before writing any code. Heed deprecation notices.

<!-- END:nextjs-agent-rules -->
