# Architecture Overview

Hyve is a personal library of saved posts and links. It is one Bun + Turborepo monorepo: a Next.js
web app that owns all data, a browser extension that reads posts on social sites, and a small shared
package with the rules both sides must agree on. This file is the high-level map; the detailed plan
(data model, phases, open questions) lives in the technical plan linked from [AGENTS.md](AGENTS.md).

## 1. Project Structure

```
hyve/
├── apps/
│   ├── web/                  # Next.js app: library UI, sign-in, API, all database access
│   │   ├── src/app/          # routes: (app)/ library pages, sign-in, api/
│   │   ├── src/components/   # library/ (Hyve UI) and ui/ (shadcn)
│   │   ├── src/lib/          # server code: actions/, data/, services/, db/, storage, link preview
│   │   ├── drizzle/          # SQL migrations
│   │   └── tests/integration # tests against Docker Postgres and RustFS
│   └── extension/            # Manifest V3 browser extension: site readers, background, toast
├── packages/
│   └── contracts/            # Zod schemas and normalizeUrl(), shared by web and extension
├── docs/development.md       # local setup
├── AGENTS.md                 # commands and rules for coding agents
├── ARCHITECTURE.md           # this document
└── DESIGN.md                 # visual design system
```

## 2. High-Level System Diagram

```mermaid
flowchart LR
    user([Bib in the browser])
    ext[Browser extension<br/>reads X, Instagram, TikTok]
    agent([Coding agent<br/>via MCP, phase 5])

    subgraph vercel[Vercel]
        web[Next.js web app<br/>pages, Server Actions, /api/v1]
    end

    subgraph neon[Neon]
        db[(Postgres + pgvector)]
        s3[(Object Storage<br/>thumbnails)]
    end

    mail[Resend<br/>magic-link email]
    ai[Google AI<br/>Gemma + embeddings, phase 4]
    sites[Public web pages]

    user --> web
    user --> ext
    ext -->|session cookie| web
    agent -.-> web
    web --> db
    web --> s3
    web --> mail
    web -.-> ai
    web -->|Open Graph fetch| sites
```

Only the web app talks to Postgres and storage. The extension and future MCP clients go through the
web app's API, so every write passes the same validation, user checks and dedupe.

### Saving a web link (phase 1)

```mermaid
sequenceDiagram
    actor U as User
    participant UI as Add link dialog
    participant SA as saveLinkAction
    participant P as Link previewer
    participant S as Object Storage
    participant DB as Postgres

    U->>UI: paste URL, pick folder
    UI->>SA: { url, folderId }
    SA->>SA: check session, normalizeUrl()
    SA->>DB: already saved? (user, canonical URL, image)
    alt already saved
        SA-->>UI: already_saved + folder name
    else new web page
        SA->>P: fetch page (5 s, public addresses only)
        P-->>SA: title, excerpt, og:image → 400 px WebP
        SA->>S: put u/{user}/i/{item}.webp
        SA->>DB: insert item + item_image (one transaction)
        SA-->>UI: saved
    end
    UI->>UI: refresh gallery
```

### Saving from the extension

```mermaid
sequenceDiagram
    actor U as User
    participant CS as Content script (site reader)
    participant BG as Extension background
    participant CDN as Site image host
    participant API as POST /api/v1/items
    participant S as Object Storage
    participant DB as Postgres

    U->>BG: right-click › Add to Hyve › folder
    BG->>CS: read-post (the clicked image's URL)
    CS->>CS: find the post around the clicked element:<br/>link, images, caption, author, image index
    CS-->>BG: post, or an error that is reported to Hyve
    BG->>CDN: download the chosen image
    BG->>BG: resize to a 400 px WebP (OffscreenCanvas)
    BG->>API: multipart metadata + thumbnail, with the Hyve session cookie
    API->>API: check origin and session, normalizeUrl(), dedupe
    API->>S: put the thumbnail (re-encoded by the server)
    API->>DB: upsert source_post, insert item + item_image
    API-->>BG: saved, already saved, or preview added
    BG->>CS: show the toast; Change moves the item (PATCH /api/v1/items/:id)
```

On any other site the menu saves the page link instead, and the server reads its preview like a
pasted link.

### Gallery reads

Pages render the first page of items on the server. Infinite scroll then calls `GET /api/v1/items`
with a cursor. Thumbnail URLs are signed per request with the signing date set to the start of the
UTC day, so a URL stays the same all day and browser caches keep working.

## 3. Core Components

### 3.1. Frontend

- **Name:** Hyve web app (`apps/web`)
- **Description:** The library: gallery, folders, Inbox, tags, item details, and sign-in.
- **Technologies:** Next.js 16 App Router with Cache Components and React Compiler, React 19,
  shadcn/ui on Base UI, Tailwind CSS 4, TanStack Query for infinite scroll.
- **Deployment:** Vercel.

### 3.2. Backend Services

#### 3.2.1. Web app server

- **Name:** the same Next.js app, server side.
- **Description:** Server Actions for changes made in the app, `/api/v1` routes for the extension
  and infinite scroll, Better Auth at `/api/auth`. Logic sits in `src/lib/services`, and every
  service function takes the user id first and filters by it.
- **Technologies:** Next.js route handlers and Server Actions, Better Auth (magic link), Drizzle ORM,
  AWS SDK for S3, sharp for thumbnails.
- **Deployment:** Vercel Functions.

#### 3.2.2. Browser extension

- **Name:** Hyve extension (`apps/extension`).
- **Description:** Adds "Add to Hyve" to the right-click menu on X, Instagram and TikTok, reads the
  post from the page, makes the thumbnail in the browser, and sends it to the web app.
- **Technologies:** Manifest V3, a background service worker, one content script per site, bundled
  with Bun.build. Thumbnails are made in the service worker with OffscreenCanvas.
- **Deployment:** loaded unpacked in Chrome or Edge; a fixed public key keeps its id stable.

## 4. Data Stores

### 4.1. Postgres

- **Name:** Neon project `hyve-db` (`main` for production, `development` for local work).
- **Type:** PostgreSQL with pgvector.
- **Purpose:** All library data and auth.
- **Key Schemas/Collections:** `user`, `session` and the other Better Auth tables; `folder`, `item`,
  `item_image`, `tag`, `item_tag`, `folder_tag`, `source_post`, `extension_error`. Later phases add
  `item_description` (embeddings) and `vision_job`.

### 4.2. Object Storage

- **Name:** Neon Object Storage bucket (RustFS in Docker for tests).
- **Type:** S3-compatible, private.
- **Purpose:** 400 px WebP thumbnails at `u/{userId}/i/{itemId}.webp`. The database stores only the
  object key; URLs are signed when a page is rendered.

## 5. External Integrations / APIs

- **Resend:** sends magic-link emails. Integration: SDK call from Better Auth's `sendMagicLink`.
  Locally, links print to the terminal instead.
- **Google AI (phase 4):** Gemma describes thumbnails; gemini-embedding-001 makes 768-dimension
  embeddings for search. Integration: REST API.
- **Public web pages:** Open Graph tags and preview images, fetched with a timeout, a size cap and a
  block on private network addresses.

## 6. Deployment & Infrastructure

- **Cloud Provider:** Vercel (app) and Neon (database and storage, through the Vercel integration).
- **Key Services Used:** Vercel Functions, Neon Postgres branches (one per preview deployment),
  Neon Object Storage.
- **CI/CD Pipeline:** GitHub Actions runs format, lint, typecheck, unit and integration tests (with
  Postgres and RustFS services). Vercel deploys on push.
- **Monitoring & Logging:** Vercel logs for now.

## 7. Security Considerations

- **Authentication:** Better Auth magic links, with sign-up closed (accounts are invited). The
  extension reuses the browser's Hyve session cookie; its origin is listed in `trustedOrigins`.
- **Authorization:** every query filters by `user_id`. Composite foreign keys (`id`, `user_id`) stop
  one user's item from pointing at another user's folder or tag, even if the code has a bug.
- **Data Encryption:** TLS in transit (`sslmode=verify-full` to Neon); storage is private and reached
  only through signed URLs.
- **Key Security Tools/Practices:** link previews refuse private and reserved addresses on every
  redirect; server-only modules import `server-only`; Zod validates every input at the boundary.

## 8. Development & Testing Environment

- **Local Setup Instructions:** see [docs/development.md](docs/development.md).
- **Testing Frameworks:** `bun test` for unit and integration tests; Playwright for end-to-end
  tests from phase 2.
- **Code Quality Tools:** oxlint (type-aware), Bun's formatter, `bun check` with TypeScript 7,
  husky + lint-staged.

## 9. Future Considerations / Roadmap

- Phase 3: paste social links and the carousel picker.
- Phase 4: AI descriptions, tags and embeddings, run with `after()` plus a daily retry cron.
- Phase 5: MCP server so coding agents can search the library.
- Phases 6 to 8: tag management, command palette, Instagram import with a sync queue, export and
  account deletion.
- Known gap: the private-address check resolves DNS before fetching but does not pin the address, so
  DNS rebinding is possible.

## 10. Project Identification

- **Project Name:** Hyve
- **Repository URL:** https://github.com/hibatillah/hyve
- **Primary Contact/Team:** Bib (Hibatillah)
- **Date of Last Update:** 2026-12-13

## 11. Glossary / Acronyms

- **Inbox:** items with no folder (`folder_id` is null). It is not a folder row.
- **Canonical URL:** a link after `normalizeUrl()`; with the image index it is the dedupe key.
- **Image index:** which image of a multi-image post an item shows.
- **Starting tags:** tags attached to a folder to guide AI tagging for items in it.
- **Source post:** one social post that may produce several items (one per picked image).
- **Day-stable signed URL:** a storage URL signed with the start of the UTC day, so it stays the same
  all day.
- **MV3:** Chrome Manifest V3, the extension format.
- **MCP:** Model Context Protocol, how coding agents call Hyve's search tools.
