"use server"

import { updateTag } from "next/cache"
import { z } from "zod"

import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { describeAfterResponse } from "@/lib/describe-trigger"
import { NotFoundError } from "@/lib/services/folders"
import { deleteTag, InvalidTagError, renameTag, TagNameTakenError } from "@/lib/services/tags"
import { getUserId } from "@/lib/session"

import { type ActionResult, signed_out, validationError } from "./action-result"

const id = z.string().min(1).max(64)

export async function renameTagAction(input: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = z.object({ tagId: id, name: z.string().max(60) }).safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		await renameTag(db, user_id, parsed.data.tagId, parsed.data.name)
		updateTag(libraryTag(user_id))
		return { data: null }
	} catch (error) {
		return knownTagError(error)
	}
}

const delete_input = z.object({
	tagId: id,
	choice: z.discriminatedUnion("kind", [
		z.object({ kind: z.literal("remove") }),
		z.object({ kind: z.literal("merge"), intoId: id }),
		z.object({ kind: z.literal("retag") }),
	]),
})

export async function deleteTagAction(input: unknown): Promise<ActionResult<{ items: number }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = delete_input.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		const { itemIds: item_ids } = await deleteTag(
			db,
			user_id,
			parsed.data.tagId,
			parsed.data.choice,
		)
		if (parsed.data.choice.kind === "retag") describeAfterResponse(user_id, item_ids)
		updateTag(libraryTag(user_id))
		return { data: { items: item_ids.length } }
	} catch (error) {
		return knownTagError(error)
	}
}

function knownTagError(error: unknown): { error: string } {
	if (error instanceof TagNameTakenError || error instanceof InvalidTagError) {
		return { error: error.message }
	}
	if (error instanceof NotFoundError) return { error: "That tag doesn’t exist anymore." }
	throw error
}
