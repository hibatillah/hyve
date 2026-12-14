---
paths:
  - "apps/web/src/lib/services/**"
  - "apps/web/src/lib/actions/**"
  - "apps/web/src/lib/data/**"
  - "apps/web/src/app/api/**"
---

# Services, actions and routes

- Services hold the domain logic and take `(db or a services object, userId, ...)`. Every query filters by `user_id`. They throw typed errors (`NotFoundError`, `FolderDepthError`, `FolderNameTakenError`, ...), never return error strings.
- Server Actions (`*.actions.ts`) start with `getUserId()` (return `signed_out` when missing), parse input with Zod, call a service, map known errors to `{ error }` and return `ActionResult`. Unknown errors are rethrown.
- `/api/v1` routes use `apiUser(request, { changes })`, validate with the schema from `@hyve/contracts`, and answer with `apiJson` / `apiError(status, code, message)`.
- `data/*.data.ts` are the server-only reads for pages; they call `requireUserId()`.
- Links are compared and stored only through `normalizeUrl()`.
- Never call the Gemini API from a route or action. Queue a job with `enqueueJob()` and let `drainJobs()` run it (`describeAfterResponse()` for right after a save), so the daily embedding budget holds.
