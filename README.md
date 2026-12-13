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
`main`. Never run `vercel env pull` at the repo root: it rewrites the root `.env.local` with that value.

## Local setup

1. `bun install`
2. `docker compose -f docker-compose.test.yml up -d` for test Postgres (port 5433) and MinIO.
3. Fill in `.env.local` at the repo root (start from `.env.example`). The web app's scripts load it
   with `bun --env-file=../../.env.local`; variables already set in the shell win. Leave the
   `VERCEL_OIDC_TOKEN` line that `vercel link` wrote there.

   | Variable                | Local value                                                                                                                  |
   | ----------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
   | `DATABASE_URL`          | `bunx neonctl connection-string development --pooled --project-id divine-dream-21322968 --org-id org-falling-cloud-39212350` |
   | `DATABASE_URL_UNPOOLED` | the same command without `--pooled`                                                                                          |
   | `BETTER_AUTH_SECRET`    | `openssl rand -base64 32`                                                                                                    |
   | `BETTER_AUTH_URL`       | `http://localhost:3000`                                                                                                      |

   For Docker instead, use `postgres://hyve:hyve@localhost:5433/hyve` for both database URLs.

4. `bun run db:migrate`, then `bun run db:invite you@example.com` (sign-up is closed).
5. `bun dev` and open http://localhost:3000. Without `RESEND_API_KEY`, the sign-in link is printed
   in the dev server's log.

The browser extension arrives in phase 2: build it and load `apps/extension/dist` as an unpacked
extension in Chrome or Edge.

See `AGENTS.md` for every command and the project rules.
