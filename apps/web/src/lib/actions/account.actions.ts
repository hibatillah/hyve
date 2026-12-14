"use server"

import { z } from "zod"

import { db } from "@/lib/db"
import { ConfirmationMismatchError, deleteAccount } from "@/lib/services/account"
import { getUserId } from "@/lib/session"
import { storage } from "@/lib/storage"

import { type ActionResult, signed_out } from "./action-result"

/** Deletes the signed-in account after the email is typed back; the session goes with the user row. */
export async function deleteAccountAction(input: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = z.object({ email: z.string().max(320) }).safeParse(input)
	if (!parsed.success) return { error: "Type your email address to confirm" }
	try {
		await deleteAccount({ db, storage }, user_id, parsed.data.email)
		return { data: null }
	} catch (error) {
		if (error instanceof ConfirmationMismatchError) return { error: error.message }
		throw error
	}
}
