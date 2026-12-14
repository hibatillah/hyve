import "server-only"

import { after } from "next/server"

import { describe_services } from "@/lib/app-services"
import { drainJobs } from "@/lib/services/describe"

/** After the response is sent, describes the items just saved (their jobs only). */
export function describeAfterResponse(item_ids: string[]): void {
	if (item_ids.length === 0 || !describe_services.vision) return
	after(async () => {
		const deadline = Date.now() + 240_000
		for (const item_id of item_ids) {
			await drainJobs(describe_services, { limit: 2, deadline, itemId: item_id }).catch((error) =>
				console.error("Describing after save failed", error),
			)
		}
	})
}
