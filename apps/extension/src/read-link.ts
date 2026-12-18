import type { ExtensionReadLinkResponse } from "@hyve/contracts"

import type { ContentMessage, ReadPostResponse } from "./messages"
import { platformOfHost } from "./sites"

const load_timeout_ms = 20_000
const read_attempts = 12
const read_interval_ms = 1_000

const sleep = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds))

/**
 * Opens a pasted social link in a background tab, waits for the site to render the post, reads it
 * with the site reader and closes the tab. The browser's own login to the site is what lets the
 * reader see the post.
 */
export async function readLinkInBackgroundTab(url: string): Promise<ExtensionReadLinkResponse> {
	let host = ""
	try {
		host = new URL(url).hostname
	} catch {
		return { error: { code: "unsupported", message: "Not a link" } }
	}
	if (!platformOfHost(host)) {
		return { error: { code: "unsupported", message: "Only X, Instagram and TikTok posts" } }
	}

	const tab = await chrome.tabs.create({ url, active: false })
	const tab_id = tab.id!
	try {
		await waitForLoad(tab_id)
		let last_failure = "The post did not appear on the page"
		let reader_failure: { code: "post_not_found" | "image_not_found"; selector: string } | undefined
		// Sites render posts after load, so the read is retried until the post's images show up.
		for (let attempt = 0; attempt < read_attempts; attempt += 1) {
			const result = await chrome.tabs
				.sendMessage<ContentMessage, ReadPostResponse>(tab_id, { type: "read-page" })
				.catch(() => null)
			if (result && "post" in result && result.post.imageUrls.length > 0) {
				return { post: result.post }
			}
			if (result && "error" in result) {
				last_failure = result.error.message
				if (result.error.code === "post_not_found" || result.error.code === "image_not_found") {
					reader_failure = { code: result.error.code, selector: result.error.selector }
				}
			}
			await sleep(read_interval_ms)
		}
		return { error: { code: "read_failed", message: last_failure, reader: reader_failure } }
	} catch (error) {
		return { error: { code: "read_failed", message: String(error).slice(0, 500) } }
	} finally {
		await chrome.tabs.remove(tab_id).catch(() => undefined)
	}
}

function waitForLoad(tab_id: number): Promise<void> {
	return new Promise((resolve, reject) => {
		const timer = setTimeout(() => {
			chrome.tabs.onUpdated.removeListener(listener)
			reject(new Error("The page took too long to load"))
		}, load_timeout_ms)
		const listener = (updated_id: number, change: { status?: string }) => {
			if (updated_id !== tab_id || change.status !== "complete") return
			clearTimeout(timer)
			chrome.tabs.onUpdated.removeListener(listener)
			resolve()
		}
		chrome.tabs.onUpdated.addListener(listener)
	})
}
