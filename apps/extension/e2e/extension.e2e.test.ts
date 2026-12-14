import { afterAll, beforeAll, expect, test } from "bun:test"
import { existsSync, readdirSync } from "node:fs"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { type BrowserContext, chromium } from "playwright-core"

/**
 * End to end in real Chromium: the built extension loads and its service worker starts, and the
 * thumbnail code (OffscreenCanvas, which Bun lacks) gives a WebP at most 400 px wide.
 * Needs a Playwright Chromium (bunx playwright-core install chromium) and `bun run build` first.
 */
const dist = join(import.meta.dir, "..", "dist")
let context: BrowserContext

/** HYVE_CHROMIUM, else the newest Chromium Playwright installed, else playwright-core's own pick. */
function chromiumPath(): string | undefined {
	if (process.env.HYVE_CHROMIUM) return process.env.HYVE_CHROMIUM
	const root = join(
		process.env.LOCALAPPDATA ?? join(process.env.HOME ?? "", ".cache"),
		"ms-playwright",
	)
	if (!existsSync(root)) return undefined
	const builds = readdirSync(root)
		.filter((name) => /^chromium-\d+$/.test(name))
		.sort((left, right) => Number(right.split("-")[1]) - Number(left.split("-")[1]))
	for (const build of builds) {
		for (const binary of [
			"chrome-win64/chrome.exe",
			"chrome-linux/chrome",
			"chrome-linux64/chrome",
		]) {
			const candidate = join(root, build, binary)
			if (existsSync(candidate)) return candidate
		}
	}
	return undefined
}
let profile: string

beforeAll(async () => {
	profile = await mkdtemp(join(tmpdir(), "hyve-e2e-"))
	context = await chromium.launchPersistentContext(profile, {
		executablePath: chromiumPath(),
		channel: "chromium",
		headless: true,
		args: [`--disable-extensions-except=${dist}`, `--load-extension=${dist}`],
	})
})

afterAll(async () => {
	await context?.close()
	await rm(profile, { recursive: true, force: true })
})

test("the built extension loads and its service worker starts", async () => {
	const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent("serviceworker"))
	expect(worker.url()).toMatch(/^chrome-extension:\/\/[a-p]{32}\/background\.js$/)
	const manifest = await worker.evaluate(() => chrome.runtime.getManifest())
	expect(manifest.manifest_version).toBe(3)
	expect(manifest.permissions).toContain("contextMenus")
}, 30_000)

test("the thumbnail step gives a WebP at most 400 px wide", async () => {
	const built = await Bun.build({
		entrypoints: [join(import.meta.dir, "..", "src", "thumbnail.ts")],
		format: "esm",
		target: "browser",
	})
	// The export line is dropped so the module body can run as a function that returns makeThumbnail.
	const source = (await built.outputs[0]!.text()).replace(/export\s*\{[^}]*\};?\s*$/, "")
	const page = await context.newPage()
	const result = await page.evaluate(async (code) => {
		const makeThumbnail = new Function(`${code}; return makeThumbnail`)() as (
			source: Blob,
		) => Promise<Blob>
		const canvas = new OffscreenCanvas(1200, 800)
		const draw = canvas.getContext("2d")!
		draw.fillStyle = "#2563eb"
		draw.fillRect(0, 0, 1200, 800)
		const thumbnail = await makeThumbnail(await canvas.convertToBlob({ type: "image/png" }))
		const bitmap = await createImageBitmap(thumbnail)
		return { type: thumbnail.type, width: bitmap.width, height: bitmap.height }
	}, source)
	expect(result).toEqual({ type: "image/webp", width: 400, height: 267 })
}, 30_000)
