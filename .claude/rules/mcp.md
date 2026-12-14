---
paths:
  - "apps/web/src/lib/mcp/**"
  - "apps/web/src/app/api/mcp/**"
  - "packages/contracts/src/mcp.ts"
---

# MCP server

- The user is the access token's `sub`, passed into `createHyveMcpServer(userId, ...)`. No tool takes a user id as input.
- Input and output schemas live in `packages/contracts/src/mcp.ts` and are shared with the tests.
- Tool errors use the plan's codes: `not_found`, `invalid_input`, `rate_limited` (with retryAfter), `unauthorized`. Map them in `guarded()`.
- Each tool description is one or two sentences on what it is for; agents choose tools by it.
- Read tools never write. `save_item` goes through the same services as the other ways in, so dedupe and `normalizeUrl()` behave the same.
- Each `search_items` call spends one embedding request from the daily budget.
