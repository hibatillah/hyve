# Development

How to run Hyve on your own machine. Every command runs from the repo root; [AGENTS.md](../AGENTS.md) lists them all with the project rules.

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
2. `bun run docker:up` for test Postgres (port 5433) and RustFS, an S3-compatible store (port 9000).
3. Fill in `.env.local` at the repo root (start from `.env.example`). The web app's scripts load it
   with `bun --env-file=../../.env.local`; variables already set in the shell win. Leave the
   `VERCEL_OIDC_TOKEN` line that `vercel link` wrote there.

   | Variable                | Local value                                                                                                                  |
   | ----------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
   | `DATABASE_URL`          | `bunx neonctl connection-string development --pooled --project-id divine-dream-21322968 --org-id org-falling-cloud-39212350` |
   | `DATABASE_URL_UNPOOLED` | the same command without `--pooled`                                                                                          |
   | `BETTER_AUTH_SECRET`    | `openssl rand -base64 32`                                                                                                    |
   | `BETTER_AUTH_URL`       | `http://localhost:3000`                                                                                                      |

   Thumbnails go to a Neon Object Storage bucket on the `development` branch. Create it once with
   `bunx neonctl buckets create hyve-thumbnails --branch development --access-level private`, then
   create credentials with `bunx neonctl credentials create --scope storage:read --scope storage:write`
   and copy the values into these variables:

   | Variable                | Local value                                                    |
   | ----------------------- | -------------------------------------------------------------- |
   | `AWS_ENDPOINT_URL_S3`   | the branch's storage endpoint (`https://br-....aws.neon.tech`) |
   | `AWS_REGION`            | the project's region, such as `us-east-1`                      |
   | `AWS_ACCESS_KEY_ID`     | from the credentials command                                   |
   | `AWS_SECRET_ACCESS_KEY` | from the credentials command                                   |
   | `S3_BUCKET`             | `hyve-thumbnails`                                              |

   For Docker instead, use `postgres://hyve:hyve@localhost:5433/hyve` for both database URLs, and
   RustFS for storage: `http://localhost:9000`, keys `hyve` / `hyve-storage-secret`, and a bucket
   you create in its console at http://localhost:9001.

4. `bun run db:migrate`, then `bun run db:invite you@example.com` (sign-up is closed).
5. `bun dev` (or `bun start` after a build) and open http://localhost:3000. Without
   `RESEND_API_KEY` and `MAIL_FROM`, the sign-in link is printed in the terminal while
   `BETTER_AUTH_URL` is a localhost address; on any other host sending fails instead.

## Browser extension

1. Add `EXTENSION_ID=pgljlebllbndfaklklbnehgmaeofejcf` to `.env.local`. The id is fixed by the
   public key in `apps/extension/extension-key.txt`, so it is the same on every machine. Hyve only
   accepts saves from that origin.
2. `bun run build:extension` builds for `http://localhost:3000`. Set `HYVE_URL` to build for
   another Hyve, for example `HYVE_URL=https://hyve.example.com bun run build:extension`.
3. In Chrome or Edge, open the extensions page, turn on Developer mode, choose **Load unpacked** and
   pick `apps/extension/dist`. After a rebuild, press the reload button on the extension's card.
4. Sign in to Hyve in the same browser profile, then right-click a post › **Add to Hyve**.

The extension uses the browser's Hyve session cookie. It stops working if the browser blocks
third-party cookies. Problems reading posts show up in Hyve under the account menu › Browser
extension.
