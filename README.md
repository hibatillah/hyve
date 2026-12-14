# Hyve

**A personal library for the posts and pages you save.**

Hyve keeps the things you bookmark on X, Instagram, TikTok and the web in one place, as a visual
gallery you can sort into folders and tags. Later phases add AI descriptions, so you can search
by what a post shows, and an MCP server, so coding agents can search your library too.

> [!NOTE]
> Hyve is a private, invite-only app in active development. Sign-up is closed.

## What you can do

- **Save a link** from any site. Hyve keeps a small thumbnail and the page's title, and tells you
  when you already saved it.
- **Browse a gallery** of everything you saved, newest first, with infinite scroll.
- **Sort with folders.** New items wait in Inbox until you file them. A folder can have a
  description and starting tags, which will guide the AI descriptions later.
- **Tag and filter.** Add tags to any item and filter the gallery by one or more of them.
- **Keep notes** on why you saved something.
- **Save from the page** with the browser extension: right-click a post on X, Instagram or TikTok,
  or any page, and pick a folder. A small note confirms it and lets you change the folder.

Coming next: previews for pasted social links, AI descriptions and search, and an MCP server for
agents.

## How it works

You sign in with a magic link sent to your email. When you save a link, Hyve fetches the page,
turns its preview image into a small thumbnail, and stores the link, title and thumbnail in your
library. Your library is visible only to you.

See [ARCHITECTURE.md](ARCHITECTURE.md) for the bigger picture, and [DESIGN.md](DESIGN.md) for the
look and feel.

## Built with

[Next.js](https://nextjs.org) and [React](https://react.dev), [shadcn/ui](https://ui.shadcn.com),
[Better Auth](https://www.better-auth.com), [Neon](https://neon.tech) Postgres and Object Storage,
[Drizzle](https://orm.drizzle.team), [Bun](https://bun.sh) and [Turborepo](https://turborepo.com),
deployed on [Vercel](https://vercel.com).

## Run it locally

You need [Bun](https://bun.sh) 1.4.4 or later and Docker.

```bash
bun install
bun run docker:up   # test database and file storage
bun dev             # open http://localhost:3000
```

> [!TIP]
> The first run needs a `.env.local` file, a migrated database and an invited account.
> [docs/development.md](docs/development.md) walks through each step.

## Project layout

| Folder               | What it is                                         |
| -------------------- | -------------------------------------------------- |
| `apps/web`           | The web app: library, sign-in and the API          |
| `apps/extension`     | The browser extension (phase 2)                    |
| `packages/contracts` | Shared rules for links and data, used by both apps |
