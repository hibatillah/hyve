import {
	type ExtensionErrorInput,
	type ExtensionPingResponse,
	type ExtensionRequest,
	type ExtensionSaveImagesResponse,
	type ExtensionSaveResult,
	type ReadPost,
	readPost,
} from "@hyve/contracts"

import {
	ApiFailure,
	getFolders,
	type HyveFolder,
	moveItem,
	reportError,
	saveItem,
	saveLink,
	SignedOutError,
} from "./api"
import { e2e_build, hyve_url } from "./config"
import { folderOfMenuItem, menu_sign_in_id, menuItems, type MenuState } from "./menus"
import type {
	BackgroundMessage,
	ContentMessage,
	FolderChoice,
	MoveItemResponse,
	ReadPostResponse,
	ToastState,
} from "./messages"
import { readLinkInBackgroundTab } from "./read-link"
import { imageLinkFor, platformOfHost } from "./sites"
import { runSyncTick, setSyncEnabled, sync_alarm, syncState } from "./sync"
import { makeThumbnail } from "./thumbnail"

const folders_key = "folders"
const refresh_alarm = "refresh-folders"

async function storedFolders(): Promise<HyveFolder[]> {
	const stored = await chrome.storage.local.get(folders_key)
	return (stored[folders_key] as HyveFolder[] | undefined) ?? []
}

/** Inbox and every folder, with "K-pop › TWICE" names, for the toast's Change list. */
async function folderChoices(): Promise<FolderChoice[]> {
	const folders = await storedFolders()
	return [
		{ id: null, name: "Inbox" },
		...folders.map((folder) => ({
			id: folder.id,
			name: (folder.path ?? folder.name).replaceAll("/", " › "),
		})),
	]
}

/** Reads the folder list from Hyve and rebuilds the right-click menu. */
async function refreshMenus(): Promise<void> {
	let state: MenuState
	try {
		const folders = await getFolders()
		await chrome.storage.local.set({ [folders_key]: folders })
		state = { signedIn: true, folders }
	} catch (error) {
		// Keep the last known folders when Hyve is unreachable; only a 401 means signed out.
		state =
			error instanceof SignedOutError
				? { signedIn: false }
				: { signedIn: true, folders: await storedFolders() }
	}
	await chrome.contextMenus.removeAll()
	for (const item of menuItems(state)) chrome.contextMenus.create(item)
}

chrome.runtime.onInstalled.addListener(() => {
	void chrome.alarms.create(refresh_alarm, { periodInMinutes: 15 })
	void refreshMenus()
})
chrome.runtime.onStartup.addListener(() => void refreshMenus())
chrome.alarms.onAlarm.addListener((alarm) => {
	if (alarm.name === refresh_alarm) void refreshMenus()
	if (alarm.name === sync_alarm) void runSyncTick()
})

// Playwright cannot click Chrome's context menu, so the test build hands the tests the same entry point.
const e2e_toasts: ToastState[] = []
if (e2e_build) {
	Object.assign(globalThis, { hyveE2E: { handleSave, refreshMenus, toasts: e2e_toasts } })
}

chrome.contextMenus.onClicked.addListener((info, tab) => {
	if (info.menuItemId === menu_sign_in_id) {
		void chrome.tabs.create({ url: `${hyve_url}/sign-in` })
		return
	}
	const folder_id = folderOfMenuItem(info.menuItemId)
	if (folder_id === undefined || tab?.id === undefined) return
	void handleSave(info, tab, folder_id)
})

async function handleSave(
	info: chrome.contextMenus.OnClickData,
	tab: chrome.tabs.Tab,
	folder_id: string | null,
): Promise<void> {
	const tab_id = tab.id!
	const page_url = info.pageUrl ?? tab.url ?? ""
	const platform = platformOfHost(safeHost(page_url))
	const frame = { frameId: info.frameId ?? 0 }

	if (!platform) {
		await showToast(tab_id, frame.frameId, { kind: "saving" }, true)
		await saveWebPage(tab_id, frame.frameId, info.linkUrl ?? page_url, folder_id)
		return
	}

	await showToast(tab_id, frame.frameId, { kind: "saving" })
	let read: ReadPostResponse
	try {
		read = await chrome.tabs.sendMessage<ContentMessage, ReadPostResponse>(
			tab_id,
			{ type: "read-post", srcUrl: info.srcUrl, linkUrl: info.linkUrl },
			frame,
		)
	} catch {
		await showToast(
			tab_id,
			frame.frameId,
			{ kind: "error", message: "Reload the page, then try again." },
			true,
		)
		return
	}
	if ("error" in read) {
		await report({ ...read.error, errorCode: read.error.code }, page_url)
		await showToast(tab_id, frame.frameId, {
			kind: "error",
			message: "Hyve couldn’t read this post.",
		})
		return
	}
	await savePost(tab_id, frame.frameId, read.post, folder_id, page_url)
}

async function savePost(
	tab_id: number,
	frame_id: number,
	post: ReadPost,
	folder_id: string | null,
	page_url: string,
): Promise<void> {
	const image_url = post.imageUrls[Math.max(post.imageIndex - 1, 0)]!
	let thumbnail: Blob
	try {
		thumbnail = await thumbnailFor(image_url)
	} catch (error) {
		await report(
			{ errorCode: "image_fetch_failed", selector: "", message: `${image_url}: ${String(error)}` },
			page_url,
		)
		await showToast(tab_id, frame_id, {
			kind: "error",
			message: "The image couldn’t be downloaded.",
		})
		return
	}
	try {
		const result = await saveItem(
			{ post, folderId: folder_id, sourceImageUrl: image_url },
			thumbnail,
		)
		await showToast(tab_id, frame_id, { kind: "saved", result, folders: await folderChoices() })
	} catch (error) {
		await showFailure(tab_id, frame_id, error, page_url)
	}
}

/** Downloads one of the post's images (the extension may, Hyve's page may not) and shrinks it. */
async function thumbnailFor(image_url: string): Promise<Blob> {
	const response = await fetch(image_url, { credentials: "omit" })
	if (!response.ok) throw new Error(`Image answered ${response.status}`)
	return makeThumbnail(await response.blob())
}

/** Saves the images picked in Hyve's carousel picker; the images not picked are never downloaded. */
async function savePickedImages(
	post: ReadPost,
	image_indexes: number[],
	folder_id: string | null,
): Promise<ExtensionSaveImagesResponse> {
	const indexes = post.postKind === "carousel" ? [...new Set(image_indexes)] : [0]
	const results: ExtensionSaveResult[] = []
	let failed = 0
	for (const index of indexes) {
		const image_url = post.imageUrls[Math.max(index - 1, 0)]
		if (!image_url) {
			failed += 1
			continue
		}
		const url =
			post.platform !== "web" && post.postKind === "carousel"
				? imageLinkFor(post.platform, post.url, index)
				: post.url
		try {
			const thumbnail = await thumbnailFor(image_url)
			results.push(
				await saveItem(
					{
						post: { ...post, url, imageIndex: index },
						folderId: folder_id,
						sourceImageUrl: image_url,
					},
					thumbnail,
				),
			)
		} catch (error) {
			if (error instanceof SignedOutError) {
				void refreshMenus()
				return { error: { code: "signed_out", message: "Sign in to Hyve first." } }
			}
			failed += 1
			await report(
				{ errorCode: "save_failed", selector: "", message: `${image_url}: ${String(error)}` },
				post.url,
			)
		}
	}
	return { results, failed }
}

async function saveWebPage(
	tab_id: number,
	frame_id: number,
	url: string,
	folder_id: string | null,
) {
	try {
		const result = await saveLink(url, folder_id)
		const folders = await folderChoices()
		const folder_name =
			result.status === "already_saved"
				? (result.folderName ?? null)
				: (folders.find((folder) => folder.id === folder_id)?.name ?? null)
		await showToast(
			tab_id,
			frame_id,
			{
				kind: "saved",
				result: {
					status: result.status,
					itemId: result.itemId,
					folderId: folder_id,
					folderName: folder_name === "Inbox" ? null : folder_name,
				},
				folders,
			},
			true,
		)
	} catch (error) {
		await showFailure(tab_id, frame_id, error, url, true)
	}
}

async function showFailure(
	tab_id: number,
	frame_id: number,
	error: unknown,
	page_url: string,
	inject = false,
) {
	if (error instanceof SignedOutError) {
		await refreshMenus()
		await showToast(
			tab_id,
			frame_id,
			{ kind: "signed_out", signInUrl: `${hyve_url}/sign-in` },
			inject,
		)
		return
	}
	if (error instanceof ApiFailure && error.code === "folder_not_found") void refreshMenus()
	const message = error instanceof ApiFailure ? error.message : "Hyve couldn’t be reached."
	if (!(error instanceof ApiFailure))
		await report({ errorCode: "save_failed", selector: "", message: String(error) }, page_url)
	await showToast(tab_id, frame_id, { kind: "error", message }, inject)
}

/** Shows the toast; on other sites the toast script is injected first (activeTab allows it). */
async function showToast(
	tab_id: number,
	frame_id: number,
	state: ToastState,
	inject = false,
): Promise<void> {
	if (e2e_build) e2e_toasts.push(state)
	try {
		if (inject) {
			await chrome.scripting.executeScript({
				target: { tabId: tab_id, frameIds: [frame_id] },
				files: ["content-page.js"],
			})
		}
		await chrome.tabs.sendMessage<ContentMessage>(
			tab_id,
			{ type: "show-toast", state },
			{ frameId: frame_id },
		)
	} catch {
		// Pages such as the Chrome Web Store refuse scripts; the save itself still happened.
	}
}

async function report(
	failure: { errorCode: ExtensionErrorInput["errorCode"]; selector: string; message: string },
	page_url: string,
): Promise<void> {
	const host = safeHost(page_url)
	if (!host) return
	await reportError({
		host,
		pageUrl: page_url,
		selector: failure.selector,
		errorCode: failure.errorCode,
		message: failure.message.slice(0, 2000),
		extensionVersion: chrome.runtime.getManifest().version,
	})
}

chrome.runtime.onMessage.addListener((message: BackgroundMessage, _sender, send_response) => {
	if (message.type !== "move-item") return false
	void (async () => {
		try {
			await moveItem(message.itemId, message.folderId)
			const folder = (await folderChoices()).find((choice) => choice.id === message.folderId)
			send_response({ ok: true, folderName: folder?.name ?? "Inbox" } satisfies MoveItemResponse)
		} catch (error) {
			if (error instanceof ApiFailure && error.code === "folder_not_found") void refreshMenus()
			send_response({
				ok: false,
				message: error instanceof SignedOutError ? "Sign in to Hyve first." : "Moving didn’t work.",
			} satisfies MoveItemResponse)
		}
	})()
	return true
})

function safeHost(url: string): string {
	try {
		return new URL(url).hostname
	} catch {
		return ""
	}
}

/** Requests from Hyve's own pages (externally_connectable): read a pasted link, save picked images. */
chrome.runtime.onMessageExternal.addListener(
	(message: ExtensionRequest, sender, send_response: (response: unknown) => void) => {
		if (sender.origin !== new URL(hyve_url).origin) return false
		if (message.type === "ping") {
			send_response({
				ok: true,
				version: chrome.runtime.getManifest().version,
			} satisfies ExtensionPingResponse)
			return false
		}
		if (message.type === "sync") {
			void setSyncEnabled(message.enabled).then(send_response)
			return true
		}
		if (message.type === "sync-status") {
			void syncState().then(({ runningUntil: _running_until, ...status }) => send_response(status))
			return true
		}
		if (message.type === "read-link") {
			void readLinkInBackgroundTab(message.url).then(async (response) => {
				// Hyve then saves the link without a picture, so the reason is kept where Settings shows it.
				if ("error" in response && response.error.code === "read_failed") {
					await report(
						{
							errorCode: response.error.reader?.code ?? "post_not_found",
							selector: response.error.reader?.selector ?? "",
							message: `Reading a pasted link: ${response.error.message}`,
						},
						message.url,
					).catch(() => undefined)
				}
				send_response(response)
			})
			return true
		}
		if (message.type === "save-images") {
			const post = readPost.safeParse(message.post)
			if (!post.success) {
				send_response({
					error: { code: "save_failed", message: "The post is not valid" },
				} satisfies ExtensionSaveImagesResponse)
				return false
			}
			void savePickedImages(post.data, message.imageIndexes, message.folderId).then(send_response)
			return true
		}
		return false
	},
)
