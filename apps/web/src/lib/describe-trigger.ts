import "server-only"

import { revalidateTag } from "next/cache"
import { after } from "next/server"

import { describe_services } from "@/lib/app-services"
import { libraryTag } from "@/lib/cache-tags"
import { drainJobs } from "@/lib/services/describe"

/**
 * Expires a user's cached library reads after background work changed them (a description or tags
 * written after the response). The next read waits for fresh data; open pages see it on their
 * next navigation or when the tab regains focus.
 */
export function expireLibrary(user_id: string): void {
	try {
		revalidateTag(libraryTag(user_id), { expire: 0 })
	} catch (error) {
		console.error("Expiring the library cache failed", error)
	}
}

/** After the response is sent, describes the items just saved (their jobs only). */
export function describeAfterResponse(user_id: string, item_ids: string[]): void {
	if (item_ids.length === 0 || !describe_services.vision) return
	after(async () => {
		const deadline = Date.now() + 240_000
		for (const item_id of item_ids) {
			await drainJobs(describe_services, { limit: 2, deadline, itemId: item_id }).catch((error) =>
				console.error("Describing after save failed", error),
			)
		}
		expireLibrary(user_id)
	})
}
