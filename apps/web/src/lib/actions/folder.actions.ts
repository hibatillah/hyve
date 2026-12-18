"use server"

import { deleteFolderInput, folderInput } from "@hyve/contracts"
import { updateTag } from "next/cache"
import { z } from "zod"

import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import {
	createFolder,
	deleteFolder,
	FolderDepthError,
	FolderNameTakenError,
	NotFoundError,
	updateFolder,
} from "@/lib/services/folders"
import { InvalidTagError } from "@/lib/services/tags"
import { getUserId } from "@/lib/session"

import { type ActionResult, signed_out, validationError } from "./action-result"

export async function createFolderAction(input: unknown): Promise<ActionResult<{ id: string }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = folderInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		const created = await createFolder(db, user_id, parsed.data)
		updateTag(libraryTag(user_id))
		return { data: { id: created.id } }
	} catch (error) {
		return knownFolderError(error)
	}
}

export async function updateFolderAction(
	folderId: string,
	input: unknown,
): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = folderInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		await updateFolder(db, user_id, z.string().min(1).parse(folderId), parsed.data)
		updateTag(libraryTag(user_id))
		return { data: null }
	} catch (error) {
		return knownFolderError(error)
	}
}

export async function deleteFolderAction(
	input: unknown,
): Promise<ActionResult<{ movedItems: number; deletedFolders: number }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = deleteFolderInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	if (parsed.data.moveTo === parsed.data.folderId) {
		return { error: "Pick a different folder for the items." }
	}
	try {
		const result = await deleteFolder(db, user_id, parsed.data.folderId, {
			moveTo: parsed.data.moveTo,
			subfolders: parsed.data.subfolders,
		})
		updateTag(libraryTag(user_id))
		return { data: result }
	} catch (error) {
		if ((error as { cause?: { code?: string } }).cause?.code === "23503") {
			return { error: "The folder you picked doesn't exist anymore." }
		}
		return knownFolderError(error)
	}
}

function knownFolderError(error: unknown): { error: string } {
	if (error instanceof FolderNameTakenError) return { error: error.message }
	if (error instanceof FolderDepthError) return { error: error.message }
	if (error instanceof NotFoundError) return { error: "That folder doesn't exist anymore." }
	if (error instanceof InvalidTagError) return { error: error.message }
	throw error
}
