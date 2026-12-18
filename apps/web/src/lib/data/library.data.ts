import "server-only"

import { desc, eq } from "drizzle-orm"
import { cacheLife, cacheTag } from "next/cache"

import { embedder, embedding_budget, vision_model } from "@/lib/ai"
import { item_services } from "@/lib/app-services"
import { mcpResource } from "@/lib/auth-config"
import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { oauthClient, oauthConsent } from "@/lib/db/schema"
import { env } from "@/lib/env"
import { accountCounts } from "@/lib/services/account"
import { descriptionCounts, embeddingRequestsToday, listStoppedJobs } from "@/lib/services/describe"
import { listExtensionErrors } from "@/lib/services/extension"
import { countInbox, getFolder, listFolders } from "@/lib/services/folders"
import { listImportMappings, syncCounts } from "@/lib/services/import"
import {
	countItems,
	type ItemScope,
	listItems,
	recentThumbnailsByFolder,
} from "@/lib/services/items"
import { listTags } from "@/lib/services/tags"
import { requireUserId } from "@/lib/session"

/*
 * Each exported read resolves the user from the session, then calls an unexported cached read
 * keyed by that user id, so no caller can ask for another user's data. The cached reads share the
 * user's library tag and the "library" profile (next.config.ts): the browser keeps them for
 * 5 minutes, the server refreshes them after a minute, and any write expires them at once.
 */

export async function getSidebarData() {
	return cachedSidebarData(await requireUserId())
}

async function cachedSidebarData(user_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	const [folders, tags, inbox_count, item_count] = await Promise.all([
		listFolders(db, user_id),
		listTags(db, user_id),
		countInbox(db, user_id),
		countItems(db, user_id),
	])
	return { folders, tags, inboxCount: inbox_count, itemCount: item_count }
}

export async function getFolderPageData(folderId: string) {
	return cachedFolderPageData(await requireUserId(), folderId)
}

async function cachedFolderPageData(user_id: string, folder_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	const [found, tags] = await Promise.all([
		getFolder(db, user_id, folder_id),
		listTags(db, user_id, { folderId: folder_id }),
	])
	return found ? { folder: found, tags } : null
}

export async function getFirstItemPage(scope: ItemScope, tagIds: string[]) {
	return cachedFirstItemPage(await requireUserId(), scope, tagIds)
}

async function cachedFirstItemPage(user_id: string, scope: ItemScope, tag_ids: string[]) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	return listItems(item_services, user_id, { scope, tagIds: tag_ids })
}

export async function getExtensionErrors() {
	return cachedExtensionErrors(await requireUserId())
}

async function cachedExtensionErrors(user_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	return listExtensionErrors(db, user_id)
}

/** Up to three recent thumbnails per folder ("" for Inbox), shown peeking out of the folder cards. */
export async function getFolderPeeks(options: { rollUp?: boolean } = {}) {
	return cachedFolderPeeks(await requireUserId(), options.rollUp ?? false)
}

async function cachedFolderPeeks(user_id: string, roll_up: boolean) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	return recentThumbnailsByFolder(item_services, user_id, { rollUp: roll_up })
}

/** Settings › Descriptions: queue counts, stopped jobs and today's embedding use. */
export async function getDescriptionSettings() {
	return cachedDescriptionSettings(await requireUserId())
}

async function cachedDescriptionSettings(user_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	const [counts, stopped, embeddings_today] = await Promise.all([
		descriptionCounts(db, user_id),
		listStoppedJobs(db, user_id),
		embedder ? embeddingRequestsToday(db, embedder.name, new Date()) : Promise.resolve(0),
	])
	return {
		counts,
		stopped,
		embeddingsToday: embeddings_today,
		budget: embedding_budget,
		visionModel: vision_model?.name ?? null,
		embeddingModel: embedder?.name ?? null,
	}
}

/** Settings › MCP: the endpoint to add to a client, and the clients this user has allowed. */
export async function getMcpSettings() {
	return cachedMcpSettings(await requireUserId())
}

async function cachedMcpSettings(user_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	const connections = await db
		.select({
			id: oauthConsent.id,
			clientId: oauthConsent.clientId,
			clientName: oauthClient.name,
			scopes: oauthConsent.scopes,
			createdAt: oauthConsent.createdAt,
		})
		.from(oauthConsent)
		.leftJoin(oauthClient, eq(oauthClient.clientId, oauthConsent.clientId))
		.where(eq(oauthConsent.userId, user_id))
		.orderBy(desc(oauthConsent.createdAt))
	return { endpoint: mcpResource(env.BETTER_AUTH_URL), connections }
}

/** Settings › Import: saved collection mappings and the sync queue's state. */
export async function getImportSettings() {
	return cachedImportSettings(await requireUserId())
}

async function cachedImportSettings(user_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	const [mappings, sync] = await Promise.all([
		listImportMappings(db, user_id),
		syncCounts(db, user_id, new Date()),
	])
	return { mappings, sync: { ...sync, pausedUntil: sync.pausedUntil?.toISOString() ?? null } }
}

export async function getAccountSettings() {
	return cachedAccountSettings(await requireUserId())
}

async function cachedAccountSettings(user_id: string) {
	"use cache"
	cacheLife("library")
	cacheTag(libraryTag(user_id))
	return accountCounts(db, user_id)
}
