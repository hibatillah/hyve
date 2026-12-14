---
paths:
  - "apps/extension/**"
---

# Browser extension

- One reader per site in `src/readers/`, tested against saved HTML in `src/readers/fixtures/` with happy-dom. When a site changes its markup, save the new page as a fixture and add a failing test before touching selectors.
- `src/config.ts` reads `HYVE_URL`, which only exists in the build (Bun.build `define`). Keep pure helpers that tests import out of modules that import `config.ts` or `api.ts` (see `og-image.ts`).
- The in-page toast and folder menu are the only hand-written UI.
- Background requests to Instagram and other sites go slowly, with pauses, and stop on a refusal (`pauseSync`). Never sync more than about 20 of Bib's real posts without asking Bib first.
- After a change: `bun run test`, `bun run build:extension`, and `bun run test:e2e` (loads `dist/` in Chromium). Bib reloads the unpacked extension in the browser.
