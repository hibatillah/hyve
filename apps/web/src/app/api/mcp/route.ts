import { requireMcpAuth } from "@better-auth/mcp"
import { createMcpHandler } from "@modelcontextprotocol/server"

import { embedder, embedding_budget } from "@/lib/ai"
import { item_services } from "@/lib/app-services"
import { auth } from "@/lib/auth"
import { mcpResource } from "@/lib/auth-config"
import { env } from "@/lib/env"
import { createHyveMcpServer } from "@/lib/mcp/server"

const dependencies = {
	items: item_services,
	search: {
		db: item_services.db,
		storage: item_services.storage,
		embedder,
		embeddingBudget: embedding_budget,
	},
}

/**
 * The MCP endpoint (stateless MCP 2026-07-28 over HTTP POST). requireMcpAuth checks the access
 * token's signature, issuer, audience and expiry; its subject is the Hyve user the tools act for.
 */
export const POST = requireMcpAuth(
	auth,
	async (request, claims) => {
		const user_id = typeof claims.sub === "string" ? claims.sub : null
		if (!user_id)
			return Response.json({ code: "unauthorized", message: "No user" }, { status: 401 })
		const handler = createMcpHandler(() => createHyveMcpServer(user_id, dependencies), {
			legacy: "reject",
		})
		return handler.fetch(request)
	},
	{ resource: mcpResource(env.BETTER_AUTH_URL) },
)
