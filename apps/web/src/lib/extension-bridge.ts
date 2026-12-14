import type {
	ExtensionReadLinkResponse,
	ExtensionRequest,
	ExtensionSaveImagesResponse,
	ExtensionSyncStatus,
	ReadPost,
} from "@hyve/contracts"

type ChromeRuntime = {
	sendMessage: (
		extension_id: string,
		message: unknown,
		callback: (response: unknown) => void,
	) => void
	lastError?: { message?: string }
}

// A background-tab read waits for the site to load and render: up to about 35 s in the extension.
const read_timeout_ms = 45_000
const save_timeout_ms = 60_000

/** chrome.runtime exists on Hyve's pages only when an installed extension lists Hyve as connectable. */
function chromeRuntime(): ChromeRuntime | null {
	const runtime = (globalThis as { chrome?: { runtime?: Partial<ChromeRuntime> } }).chrome?.runtime
	return typeof runtime?.sendMessage === "function" ? (runtime as ChromeRuntime) : null
}

/** Sends one request to the Hyve extension; null when it is missing, fails or does not answer in time. */
function askExtension<T>(
	extension_id: string,
	message: ExtensionRequest,
	timeout_ms: number,
): Promise<T | null> {
	const runtime = chromeRuntime()
	if (!runtime) return Promise.resolve(null)
	return new Promise((resolve) => {
		const timer = setTimeout(() => resolve(null), timeout_ms)
		try {
			runtime.sendMessage(extension_id, message, (response) => {
				clearTimeout(timer)
				// Reading lastError marks it handled; a missing extension lands here.
				resolve(runtime.lastError ? null : ((response as T | undefined) ?? null))
			})
		} catch {
			clearTimeout(timer)
			resolve(null)
		}
	})
}

/** Asks the extension to open the post in a background tab and read it. */
export async function readLinkWithExtension(
	extension_id: string,
	url: string,
): Promise<ReadPost | null> {
	const response = await askExtension<ExtensionReadLinkResponse>(
		extension_id,
		{ type: "read-link", url },
		read_timeout_ms,
	)
	return response && "post" in response ? response.post : null
}

/** Asks the extension to download, thumbnail and save the picked images of a post. */
export async function saveImagesWithExtension(
	extension_id: string,
	input: { post: ReadPost; imageIndexes: number[]; folderId: string | null },
): Promise<ExtensionSaveImagesResponse> {
	const response = await askExtension<ExtensionSaveImagesResponse>(
		extension_id,
		{ type: "save-images", ...input },
		save_timeout_ms,
	)
	return (
		response ?? { error: { code: "save_failed", message: "The Hyve extension didn’t answer." } }
	)
}

/** Which images to save without asking: the one the link names, or the only one there is. */
export function imagesToSave(post: ReadPost, link_image_index: number): number[] | null {
	if (post.postKind !== "carousel") return [0]
	if (link_image_index > 0) return [Math.min(link_image_index, post.imageUrls.length)]
	return post.imageUrls.length > 1 ? null : [1]
}

/** Starts or stops the extension's thumbnail sync; null when the extension did not answer. */
export function setExtensionSync(
	extension_id: string,
	enabled: boolean,
): Promise<ExtensionSyncStatus | null> {
	return askExtension(extension_id, { type: "sync", enabled }, 5_000)
}

export function extensionSyncStatus(extension_id: string): Promise<ExtensionSyncStatus | null> {
	return askExtension(extension_id, { type: "sync-status" }, 3_000)
}
