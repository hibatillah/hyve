"use server"

import { updateTag } from "next/cache"
import { after } from "next/server"
import { z } from "zod"

import { describe_services } from "@/lib/app-services"
import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { describeAfterResponse, expireLibrary } from "@/lib/describe-trigger"
import { drainJobs, enqueueJob, enqueueWaitingItems, retryDeadJob } from "@/lib/services/describe"
import { getUserId } from "@/lib/session"

import { type ActionResult, signed_out } from "./action-result"

const id = z.string().min(1).max(64)

/** Settings › Descriptions › Describe now: queues every waiting item, then works through some. */
export async function describeNowAction(): Promise<ActionResult<{ queued: number }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	if (!describe_services.vision) {
		return { error: "GOOGLE_AI_API_KEY is not set, so Hyve can’t describe items yet." }
	}
	const queued = await enqueueWaitingItems(db, user_id)
	after(async () => {
		await drainJobs(describe_services, {
			limit: 25,
			deadline: Date.now() + 240_000,
			userId: user_id,
		})
		expireLibrary(user_id)
	})
	updateTag(libraryTag(user_id))
	return { data: { queued } }
}

export async function retryJobAction(job_id: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = id.safeParse(job_id)
	if (!parsed.success) return { error: "Invalid job" }
	await retryDeadJob(db, user_id, parsed.data)
	updateTag(libraryTag(user_id))
	return { data: null }
}

/** Item detail buttons: Re-describe reruns Gemma on the image; Re-tag only reruns the tags. */
export async function requeueItemAction(input: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = z.object({ itemId: id, kind: z.enum(["describe", "retag"]) }).safeParse(input)
	if (!parsed.success) return { error: "Invalid request" }
	const owned = await db.query.item.findFirst({
		columns: { id: true },
		where: (item, { and, eq }) => and(eq(item.id, parsed.data.itemId), eq(item.userId, user_id)),
	})
	if (!owned) return { error: "That item doesn’t exist anymore." }
	await enqueueJob(db, user_id, parsed.data.itemId, parsed.data.kind)
	describeAfterResponse(user_id, [parsed.data.itemId])
	updateTag(libraryTag(user_id))
	return { data: null }
}
