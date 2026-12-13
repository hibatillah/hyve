# Hyve

A personal library for saved posts and links from X, Instagram, TikTok and the web, with AI
descriptions and MCP search for coding agents.

## Databases

| Where               | Database                                                          |
| ------------------- | ----------------------------------------------------------------- |
| Production          | Neon project `hyve-db` (Vercel-managed, Singapore), branch `main` |
| Preview deployments | a Neon branch per deployment, made by the Vercel integration      |
| Local development   | Neon branch `development`, or Docker Postgres                     |
| Tests               | Docker Postgres (`hyve_test`, recreated by the integration tests) |

The Vercel integration also gives the Development environment a `DATABASE_URL` that points at
`main`. Do not use `vercel env pull` for local work; build `.env.local` as below.

## Local setup

1. `bun install`
2. `docker compose -f docker-compose.test.yml up -d` for test Postgres (port 5433) and MinIO.
3. Create `apps/web/.env.local` from `.env.example`. For the Neon `development` branch, after
   `bunx neonctl login`:

   ```bash
   cd apps/web
   NEON="--project-id divine-dream-21322968 --org-id org-falling-cloud-39212350"
   {
     echo "DATABASE_URL=$(bunx neonctl connection-string development --pooled $NEON)"
     echo "DATABASE_URL_UNPOOLED=$(bunx neonctl connection-string development $NEON)"
     echo "BETTER_AUTH_SECRET=$(openssl rand -base64 32)"
     echo "BETTER_AUTH_URL=http://localhost:3000"
   } > .env.local
   ```

   For Docker instead, use `postgres://hyve:hyve@localhost:5433/hyve` for both URLs.

4. `bun run db:migrate`, then `bun run db:invite you@example.com` (sign-up is closed).
5. `bun dev` and open http://localhost:3000. Without `RESEND_API_KEY`, the sign-in link is printed
   in the dev server's log.

The browser extension arrives in phase 2: build it and load `apps/extension/dist` as an unpacked
extension in Chrome or Edge.

See `AGENTS.md` for every command and the project rules.
