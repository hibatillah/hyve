import type { NextRequest } from "next/server"
import { z } from "zod"

import { apiJson, apiUser } from "@/lib/api"
import { db } from "@/lib/db"
import { claimSyncBatch } from "@/lib/services/import"

/** The extension claims the next posts to fetch a thumbnail for, leased for five minutes. */
export async function GET(request: NextRequest) {
	const user = await apiUser(request, { changes: false })
	if ("response" in user) return user.response
	const limit = z.coerce
		.number()
		.int()
		.min(1)
		.max(50)
		.catch(20)
		.parse(request.nextUrl.searchParams.get("limit") ?? 20)
	const batch = await claimSyncBatch(db, user.userId, limit, new Date())
	return apiJson({ items: batch.items, pausedUntil: batch.pausedUntil?.toISOString() ?? null })
}
