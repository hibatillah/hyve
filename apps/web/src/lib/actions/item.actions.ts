"use server"

import {
	InvalidUrlError,
	itemTagInput,
	moveItemInput,
	removeItemTagInput,
	saveLinkInput,
	updateItemTextInput,
} from "@hyve/contracts"
import { updateTag } from "next/cache"
import { after } from "next/server"

import { item_services } from "@/lib/app-services"
import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { isForeignKeyViolation } from "@/lib/db/errors"
import { describeAfterResponse } from "@/lib/describe-trigger"
import { BlockedAddressError } from "@/lib/public-fetch"
import { NotFoundError } from "@/lib/services/folders"
import {
	deleteItem,
	moveItem,
	saveLink,
	type SaveLinkResult,
	updateItemText,
} from "@/lib/services/items"
import { addTagToItem, InvalidTagError, removeTagFromItem } from "@/lib/services/tags"
import { getUserId } from "@/lib/session"
import { storage } from "@/lib/storage"

import { type ActionResult, signed_out, validationError } from "./action-result"

export async function saveLinkAction(input: unknown): Promise<ActionResult<SaveLinkResult>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = saveLinkInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		const { withoutPreview: without_preview, ...link } = parsed.data
		const result = await saveLink(item_services, user_id, link, { askExtension: !without_preview })
		if (result.status === "saved") describeAfterResponse(user_id, [result.itemId])
		if (result.status !== "needs_extension") updateTag(libraryTag(user_id))
		return { data: result }
	} catch (error) {
		if (error instanceof InvalidUrlError) return { error: "That link isn't valid." }
		if (error instanceof BlockedAddressError) {
			return { error: "Hyve can't save links to local or private network addresses." }
		}
		if (isForeignKeyViolation(error)) return { error: "That folder doesn't exist anymore." }
		throw error
	}
}

export async function moveItemAction(input: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = moveItemInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		await moveItem(db, user_id, parsed.data.itemId, parsed.data.folderId)
	} catch (error) {
		if (error instanceof NotFoundError) return { error: "That item doesn't exist anymore." }
		if (isForeignKeyViolation(error)) return { error: "That folder doesn't exist anymore." }
		throw error
	}
	updateTag(libraryTag(user_id))
	return { data: null }
}

export async function updateItemTextAction(input: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = updateItemTextInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		await updateItemText(db, user_id, parsed.data.itemId, parsed.data)
	} catch (error) {
		if (error instanceof NotFoundError) return { error: "That item doesn't exist anymore." }
		throw error
	}
	updateTag(libraryTag(user_id))
	return { data: null }
}

export async function deleteItemAction(itemId: string): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	try {
		const { objectKey } = await deleteItem(db, user_id, itemId)
		if (objectKey) after(() => storage.deleteObject(objectKey))
	} catch (error) {
		if (error instanceof NotFoundError) return { error: "That item doesn't exist anymore." }
		throw error
	}
	updateTag(libraryTag(user_id))
	return { data: null }
}

export async function addItemTagAction(
	input: unknown,
): Promise<ActionResult<{ id: string; name: string }>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = itemTagInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	try {
		const tag = await addTagToItem(db, user_id, parsed.data.itemId, parsed.data.name)
		updateTag(libraryTag(user_id))
		return { data: tag }
	} catch (error) {
		if (error instanceof InvalidTagError) return { error: error.message }
		if (isForeignKeyViolation(error)) return { error: "That item doesn't exist anymore." }
		throw error
	}
}

export async function removeItemTagAction(input: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = removeItemTagInput.safeParse(input)
	if (!parsed.success) return validationError(parsed.error)
	await removeTagFromItem(db, user_id, parsed.data.itemId, parsed.data.tagId)
	updateTag(libraryTag(user_id))
	return { data: null }
}
