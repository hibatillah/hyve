"use server"

import { updateTag } from "next/cache"
import { z } from "zod"

import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { resolveExtensionError } from "@/lib/services/extension"
import { NotFoundError } from "@/lib/services/folders"
import { getUserId } from "@/lib/session"

import { type ActionResult, signed_out } from "./action-result"

export async function resolveExtensionErrorAction(errorId: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = z.string().min(1).max(64).safeParse(errorId)
	if (!parsed.success) return { error: "That report doesn't exist." }
	try {
		await resolveExtensionError(db, user_id, parsed.data)
	} catch (error) {
		if (error instanceof NotFoundError) return { error: "That report doesn't exist anymore." }
		throw error
	}
	updateTag(libraryTag(user_id))
	return { data: null }
}
