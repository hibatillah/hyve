import { createHash } from "node:crypto"
import { existsSync, readdirSync } from "node:fs"
import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"

import { CreateBucketCommand } from "@aws-sdk/client-s3"
import { type BrowserContext, chromium, type Page, type Worker } from "playwright-core"
import sharp from "sharp"

import { createAuth } from "../../src/lib/auth-config"
import { createDatabase } from "../../src/lib/db/client"
import { inviteUser } from "../../src/lib/invite"
import { createStorage } from "../../src/lib/storage-client"
import { resetDatabase } from "../integration/test-database"

/**
 * Everything the end-to-end tests need: a fresh hyve_e2e database and bucket, the built web app
 * on its own port, the extension built for that app with the test hook, and Chromium with the
 * extension loaded and a signed-in session. Needs Docker (bun run docker:up), `bun run build`
 * in apps/web, and a Playwright Chromium.
 */
// The one Chrome API the evaluated worker code uses; the web app does not install @types/chrome.
declare const chrome: { tabs: { query(query: { url: string }): Promise<{ id?: number }[]> } }

export const app_port = 3210
export const app_url = `http://localhost:${app_port}`
export const e2e_email = "e2e@example.com"

const web_dir = join(import.meta.dir, "..", "..")
const extension_dir = join(web_dir, "..", "extension")
const database_url = process.env.E2E_DATABASE_URL ?? "postgres://hyve:hyve@localhost:5433/hyve_e2e"
const secret = "e2e-test-secret-000000000000000000000000"
const storage_settings = {
	endpoint: process.env.TEST_S3_ENDPOINT ?? "http://localhost:9000",
	region: "us-east-1",
	accessKeyId: "hyve",
	secretAccessKey: "hyve-storage-secret",
	bucket: "hyve-e2e",
}

/** Chrome derives an unpacked extension's id from its public key: sha256, first 16 bytes, a–p. */
export function extensionIdFromKey(public_key_base64: string): string {
	const digest = createHash("sha256").update(Buffer.from(public_key_base64, "base64")).digest("hex")
	return [...digest.slice(0, 32)]
		.map((digit) => String.fromCharCode(97 + Number.parseInt(digit, 16)))
		.join("")
}

/** HYVE_CHROMIUM, else the newest Chromium Playwright installed. */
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

async function waitForApp(timeout_ms: number) {
	const deadline = Date.now() + timeout_ms
	while (Date.now() < deadline) {
		const response = await fetch(`${app_url}/sign-in`).catch(() => null)
		if (response?.ok) return
		await Bun.sleep(500)
	}
	throw new Error(`The app did not answer on ${app_url} within ${timeout_ms / 1000} s`)
}

/** A small solid image for the routed Instagram CDN, different per name. */
async function fakeImage(seed: number): Promise<Buffer> {
	return sharp({
		create: { width: 1080, height: 1350, channels: 3, background: { r: seed, g: 90, b: 200 } },
	})
		.jpeg()
		.toBuffer()
}

export type Harness = {
	database: ReturnType<typeof createDatabase>
	storage: ReturnType<typeof createStorage>
	context: BrowserContext
	worker: Worker
	userId: string
	stop: () => Promise<void>
}

export async function startHarness(): Promise<Harness> {
	await resetDatabase(database_url)
	const database = createDatabase(database_url)
	const storage = createStorage(storage_settings)
	await storage.client
		.send(new CreateBucketCommand({ Bucket: storage_settings.bucket }))
		.catch((error: { name?: string }) => {
			if (error.name !== "BucketAlreadyOwnedByYou" && error.name !== "BucketAlreadyExists")
				throw error
		})

	const key = (await Bun.file(join(extension_dir, "extension-key.txt")).text()).trim()
	const extension_id = extensionIdFromKey(key)

	// The app as built by `bun run build`, started with test settings instead of .env.local.
	const app = Bun.spawn(["bun", "--bun", "next", "start", "--port", String(app_port)], {
		cwd: web_dir,
		env: {
			...process.env,
			NODE_ENV: "production",
			DATABASE_URL: database_url,
			BETTER_AUTH_URL: app_url,
			BETTER_AUTH_SECRET: secret,
			AWS_ENDPOINT_URL_S3: storage_settings.endpoint,
			AWS_REGION: storage_settings.region,
			AWS_ACCESS_KEY_ID: storage_settings.accessKeyId,
			AWS_SECRET_ACCESS_KEY: storage_settings.secretAccessKey,
			S3_BUCKET: storage_settings.bucket,
			EXTENSION_ID: extension_id,
			GOOGLE_AI_API_KEY: "",
			RESEND_API_KEY: "",
		},
		stdout: "ignore",
		stderr: "inherit",
	})

	// The extension, built for this app with the test hook, into its own folder.
	const extension_out = await mkdtemp(join(tmpdir(), "hyve-e2e-extension-"))
	const built = Bun.spawnSync(["bun", "run", "build.ts"], {
		cwd: extension_dir,
		env: { ...process.env, HYVE_URL: app_url, HYVE_E2E: "1", EXTENSION_OUT_DIR: extension_out },
		stderr: "inherit",
	})
	if (built.exitCode !== 0) throw new Error("Building the extension for the e2e tests failed")

	await waitForApp(60_000)

	// An invited user signs in with a magic link captured here instead of emailed.
	const links: string[] = []
	const auth = createAuth({
		db: database.db,
		mailSender: {
			async sendMagicLink({ url }) {
				links.push(url)
			},
		},
		baseURL: app_url,
		secret,
	})
	const { user } = await inviteUser(auth, e2e_email, "E2E")
	await auth.api.signInMagicLink({
		body: { email: e2e_email, callbackURL: "/" },
		headers: new Headers(),
	})
	const magic_link = links.at(-1)
	if (!magic_link) throw new Error("No magic link was produced")

	const profile = await mkdtemp(join(tmpdir(), "hyve-e2e-profile-"))
	const context = await chromium.launchPersistentContext(profile, {
		executablePath: chromiumPath(),
		channel: "chromium",
		headless: true,
		args: [`--disable-extensions-except=${extension_out}`, `--load-extension=${extension_out}`],
	})

	// Instagram is never contacted: its pages and CDN pictures are answered from fixtures.
	const post_html = await Bun.file(join(import.meta.dir, "fixtures", "instagram-post.html")).text()
	await context.route("https://www.instagram.com/**", (route) =>
		route.fulfill({ status: 200, contentType: "text/html; charset=utf-8", body: post_html }),
	)
	await context.route("https://scontent.cdninstagram.com/**", async (route) => {
		const seed =
			Number(
				route
					.request()
					.url()
					.match(/e2e-(\d)/)?.[1] ?? 9,
			) * 40
		route.fulfill({ status: 200, contentType: "image/jpeg", body: await fakeImage(seed) })
	})

	const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent("serviceworker"))
	const sign_in = await context.newPage()
	await sign_in.goto(magic_link)
	await sign_in.waitForURL(`${app_url}/**`)
	await sign_in.close()

	return {
		database,
		storage,
		context,
		worker,
		userId: user.id,
		async stop() {
			await context.close()
			app.kill()
			await app.exited
			await database.pool.end()
			await rm(profile, { recursive: true, force: true })
			await rm(extension_out, { recursive: true, force: true })
		},
	}
}

/**
 * What a right-click › Add to Hyve › <folder> does: the content script remembers the clicked
 * image, then the background's handleSave runs with the menu click's data.
 */
export async function saveFromMenu(
	harness: Harness,
	page: Page,
	image_selector: string,
	folder_id: string | null,
) {
	const image = page.locator(image_selector)
	await image.dispatchEvent("contextmenu")
	const src_url = await image.getAttribute("src")
	const page_url = page.url()
	await harness.worker.evaluate(
		async ({ src_url: src, page_url: url, folder_id: folder }) => {
			const [tab] = await chrome.tabs.query({ url })
			const hook = (globalThis as unknown as { hyveE2E: { handleSave: Function } }).hyveE2E
			await hook.handleSave(
				{
					menuItemId: folder ? `hyve:folder:${folder}` : "hyve:inbox",
					srcUrl: src,
					pageUrl: url,
					frameId: 0,
				},
				tab,
				folder,
			)
		},
		{ src_url, page_url, folder_id },
	)
}

/** The toasts the background showed, in order (only recorded in the test build). */
export async function toastsShown(
	harness: Harness,
): Promise<{ kind: string; result?: { status: string } }[]> {
	return harness.worker.evaluate(
		() => (globalThis as unknown as { hyveE2E: { toasts: unknown[] } }).hyveE2E.toasts,
	) as Promise<{ kind: string; result?: { status: string } }[]>
}
