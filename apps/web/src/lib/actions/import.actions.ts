"use server"

import { updateTag } from "next/cache"
import { z } from "zod"

import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { isForeignKeyViolation } from "@/lib/db/errors"
import {
	finishImportRun,
	prioritizeSync,
	saveImportMappings,
	startImportRun,
} from "@/lib/services/import"
import { getUserId } from "@/lib/session"

import { type ActionResult, signed_out, validationError } from "./action-result"

const id = z.string().min(1).max(64)

/** Saves the collection → folder choices, then starts (or resumes) the import run. */
export async function startInstagramImportAction(
	input: unknown,
): Promise<ActionResult<{ runId: string; nextChunk: number }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = z
		.object({
			mappings: z
				.array(z.object({ collection: z.string().min(1).max(200), folderId: id.nullable() }))
				.max(200),
		})
		.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		await saveImportMappings(db, user_id, parsed.data.mappings)
	} catch (error) {
		if (isForeignKeyViolation(error)) return { error: "One of the folders doesn’t exist anymore." }
		throw error
	}
	const run = await startImportRun(db, user_id)
	const cursor = run.cursor as { nextChunk?: number } | null
	return { data: { runId: run.id, nextChunk: cursor?.nextChunk ?? 0 } }
}

export async function finishInstagramImportAction(
	run_id: unknown,
): Promise<ActionResult<{ created: number; skippedDuplicate: number; failed: number }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = id.safeParse(run_id)
	if (!parsed.success) return { error: "Invalid run" }
	const run = await finishImportRun(db, user_id, parsed.data)
	updateTag(libraryTag(user_id))
	return {
		data: { created: run.created, skippedDuplicate: run.skippedDuplicate, failed: run.failed },
	}
}

/** Opening an item that still waits for its thumbnail moves it to the front of the sync queue. */
export async function prioritizeSyncAction(item_id: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = id.safeParse(item_id)
	if (!parsed.success) return { error: "Invalid item" }
	await prioritizeSync(db, user_id, parsed.data)
	return { data: null }
}
