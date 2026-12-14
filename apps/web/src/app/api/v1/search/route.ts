import type { NextRequest } from "next/server"
import { z } from "zod"

import { embedder, embedding_budget } from "@/lib/ai"
import { apiError, apiJson, apiUser } from "@/lib/api"
import { item_services } from "@/lib/app-services"
import { NotFoundError } from "@/lib/services/folders"
import { searchItems } from "@/lib/services/search"

const search_query = z.object({
	q: z.string().trim().min(1).max(200),
	meaning: z.enum(["0", "1"]).default("0"),
})

/**
 * The Cmd+K palette's item search. As you type it matches tags, titles and descriptions; "by
 * meaning" also embeds the query (one request from the daily budget) for a vector search.
 */
export async function GET(request: NextRequest) {
	const user = await apiUser(request, { changes: false })
	if ("response" in user) return user.response
	const parsed = search_query.safeParse(Object.fromEntries(request.nextUrl.searchParams))
	if (!parsed.success) return apiError(400, "invalid_input", "Type something to search for")
	try {
		const result = await searchItems(
			{
				db: item_services.db,
				storage: item_services.storage,
				embedder: parsed.data.meaning === "1" ? embedder : null,
				embeddingBudget: embedding_budget,
			},
			user.userId,
			{ query: parsed.data.q, limit: 8 },
		)
		return apiJson(result)
	} catch (error) {
		if (error instanceof NotFoundError) return apiError(404, "not_found", error.message)
		throw error
	}
}
