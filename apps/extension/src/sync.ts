import type { ExtensionSyncStatus } from "@hyve/contracts"

import { claimSyncBatch, failSyncItem, pauseSync, SignedOutError, uploadSyncThumbnail } from "./api"
import { ogImageFrom } from "./og-image"
import { makeThumbnail } from "./thumbnail"

export const sync_alarm = "sync-queue"
/** Posts per alarm tick, and the random wait between them; starting points to test, not known limits. */
export const sync_batch_size = 5
const delay_range_ms = [2_500, 6_000] as const
const state_key = "sync"

type SyncState = ExtensionSyncStatus & { runningUntil: number }

export async function syncState(): Promise<SyncState> {
	const stored = (await chrome.storage.local.get(state_key))[state_key] as SyncState | undefined
	return stored ?? { enabled: false, lastRunAt: null, lastError: null, runningUntil: 0 }
}

async function saveState(change: Partial<SyncState>) {
	await chrome.storage.local.set({ [state_key]: { ...(await syncState()), ...change } })
}

/** Turns the queue on or off; while on, the alarm wakes the service worker every minute. */
export async function setSyncEnabled(enabled: boolean): Promise<ExtensionSyncStatus> {
	await saveState({ enabled, lastError: null })
	if (enabled) {
		await chrome.alarms.create(sync_alarm, { periodInMinutes: 1, delayInMinutes: 0.1 })
	} else {
		await chrome.alarms.clear(sync_alarm)
	}
	const { runningUntil: _running_until, ...status } = await syncState()
	return status
}

/** Instagram said no (rate limit or login wall): the whole queue pauses. */
class RefusedError extends Error {
	constructor(
		message: string,
		readonly retryAfter?: number,
	) {
		super(message)
	}
}

const sleep = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds))

/**
 * Fetches an Instagram post page with the browser's own login (the extension's host permission
 * sends the cookies) and returns its picture. Whether Instagram accepts these background requests
 * is unconfirmed: test with a few posts first.
 */
async function instagramThumbnail(post_url: string): Promise<Blob> {
	const page = await fetch(post_url, { credentials: "include", redirect: "follow" })
	if (page.status === 429 || page.status === 403) {
		const retry_after = Number(page.headers.get("retry-after"))
		throw new RefusedError(
			`Instagram answered ${page.status}`,
			retry_after > 0 ? retry_after : undefined,
		)
	}
	if (new URL(page.url).pathname.startsWith("/accounts/login")) {
		throw new RefusedError("Instagram asks to log in")
	}
	if (!page.ok) throw new Error(`The post page answered ${page.status}`)
	const image_url = ogImageFrom(await page.text())
	if (!image_url) throw new Error("The post page has no picture (og:image)")
	const image = await fetch(image_url, { credentials: "omit" })
	if (!image.ok) throw new Error(`The picture answered ${image.status}`)
	return makeThumbnail(await image.blob())
}

/** One alarm tick: claim a few posts, fetch each with a pause between, report every result. */
export async function runSyncTick(): Promise<void> {
	const state = await syncState()
	if (!state.enabled || state.runningUntil > Date.now()) return
	await saveState({ runningUntil: Date.now() + 55_000, lastRunAt: new Date().toISOString() })
	try {
		const batch = await claimSyncBatch(sync_batch_size)
		if (batch.pausedUntil) {
			await saveState({ lastError: `Paused until ${batch.pausedUntil}` })
			return
		}
		for (const [position, item] of batch.items.entries()) {
			if (position > 0) {
				await sleep(delay_range_ms[0] + Math.random() * (delay_range_ms[1] - delay_range_ms[0]))
			}
			if (item.platform !== "instagram") {
				await failSyncItem(item.id, "Only Instagram posts sync for now")
				continue
			}
			try {
				await uploadSyncThumbnail(item.id, await instagramThumbnail(item.url))
			} catch (error) {
				if (error instanceof RefusedError) {
					await pauseSync(error.message, error.retryAfter)
					await saveState({ lastError: error.message })
					return
				}
				if (error instanceof SignedOutError) throw error
				await failSyncItem(item.id, String(error).slice(0, 500))
			}
		}
		await saveState({ lastError: null })
	} catch (error) {
		await saveState({
			lastError:
				error instanceof SignedOutError ? "Signed out of Hyve" : String(error).slice(0, 300),
			...(error instanceof SignedOutError ? { enabled: false } : {}),
		})
		if (error instanceof SignedOutError) await chrome.alarms.clear(sync_alarm)
	} finally {
		await saveState({ runningUntil: 0 })
	}
}
