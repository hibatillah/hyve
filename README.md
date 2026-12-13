# Hyve

A personal library for saved posts and links from X, Instagram, TikTok and the web, with AI
descriptions and MCP search for coding agents.

## Local setup

1. `bun install`
2. `docker compose -f docker-compose.test.yml up -d` for Postgres with pgvector and MinIO.
3. Copy `.env.example` to `apps/web/.env.local` and fill it in. For the Docker database use
   `postgres://hyve:hyve@localhost:5433/hyve` for both database URLs, and generate
   `BETTER_AUTH_SECRET` with `bun x auth@latest secret`.
4. `bun run db:migrate`, then `bun run db:invite you@example.com` (sign-up is closed).
5. `bun dev` and open http://localhost:3000. Without `RESEND_API_KEY`, the sign-in link is printed
   in the dev server's log.

The browser extension arrives in phase 2: build it and load `apps/extension/dist` as an unpacked
extension in Chrome or Edge.

See `AGENTS.md` for every command and the project rules.
