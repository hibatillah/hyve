import {
	type ApiError,
	type ExtensionErrorInput,
	type ExtensionSaveInput,
	type ExtensionSaveResult,
	extensionSaveResult,
	type SyncBatch,
	syncBatch,
} from "@hyve/contracts"

import { hyve_url } from "./config"

export class SignedOutError extends Error {
	constructor() {
		super("Signed out of Hyve")
		this.name = "SignedOutError"
	}
}

export class ApiFailure extends Error {
	constructor(
		readonly code: string,
		message: string,
	) {
		super(message)
		this.name = "ApiFailure"
	}
}

/** Calls Hyve with the browser's Hyve session cookie (the extension has host permission). */
async function request(path: string, init: RequestInit = {}): Promise<Response> {
	const response = await fetch(`${hyve_url}${path}`, { ...init, credentials: "include" })
	if (response.status === 401) throw new SignedOutError()
	if (!response.ok) {
		const body = (await response.json().catch(() => null)) as ApiError | null
		throw new ApiFailure(
			body?.code ?? "http_error",
			body?.message ?? `Hyve answered ${response.status}`,
		)
	}
	return response
}

export type HyveFolder = { id: string; name: string; parentId: string | null; path: string }

export async function getFolders(): Promise<HyveFolder[]> {
	const body = (await (await request("/api/v1/folders")).json()) as { folders: HyveFolder[] }
	return body.folders
}

export async function saveItem(
	input: ExtensionSaveInput,
	thumbnail: Blob,
): Promise<ExtensionSaveResult> {
	const form = new FormData()
	form.set("metadata", JSON.stringify(input))
	form.set("thumbnail", thumbnail, "thumbnail.webp")
	const response = await request("/api/v1/items", { method: "POST", body: form })
	return extensionSaveResult.parse(await response.json())
}

export async function saveLink(
	url: string,
	folder_id: string | null,
): Promise<{ status: "saved" | "already_saved"; itemId: string; folderName?: string | null }> {
	const response = await request("/api/v1/links", {
		method: "POST",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({ url, folderId: folder_id }),
	})
	return response.json()
}

export async function moveItem(item_id: string, folder_id: string | null): Promise<void> {
	await request(`/api/v1/items/${encodeURIComponent(item_id)}`, {
		method: "PATCH",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({ folderId: folder_id }),
	})
}

export async function reportError(report: ExtensionErrorInput): Promise<void> {
	await request("/api/v1/extension/errors", {
		method: "POST",
		headers: { "content-type": "application/json" },
		body: JSON.stringify(report),
	}).catch(() => undefined)
}

export async function claimSyncBatch(limit: number): Promise<SyncBatch> {
	const response = await request(`/api/v1/sync/next?limit=${limit}`)
	return syncBatch.parse(await response.json())
}

export async function uploadSyncThumbnail(item_id: string, thumbnail: Blob): Promise<void> {
	const form = new FormData()
	form.set("thumbnail", thumbnail, "thumbnail.webp")
	await request(`/api/v1/sync/${encodeURIComponent(item_id)}`, { method: "POST", body: form })
}

export async function failSyncItem(item_id: string, error: string): Promise<void> {
	await request(`/api/v1/sync/${encodeURIComponent(item_id)}`, {
		method: "POST",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({ error }),
	})
}

export async function pauseSync(reason: string, retry_after?: number): Promise<void> {
	await request("/api/v1/sync/pause", {
		method: "POST",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({ reason, retryAfter: retry_after }),
	})
}
