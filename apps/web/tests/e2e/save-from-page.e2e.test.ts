import { afterAll, beforeAll, describe, expect, test } from "bun:test"

import { HeadObjectCommand } from "@aws-sdk/client-s3"
import { and, eq } from "drizzle-orm"

import { item, itemImage, sourcePost } from "../../src/lib/db/schema"
import { createFolder } from "../../src/lib/services/folders"
import { app_url, type Harness, saveFromMenu, startHarness, toastsShown } from "./harness"

// The plan's end-to-end case: load the extension, save from a page served locally, see the item
// in Hyve and the toast. Run with `bun run test:e2e` after `bun run build` and `bun run docker:up`.
let harness: Harness
const post_url = "https://www.instagram.com/p/E2ETEST01/"

beforeAll(async () => {
	harness = await startHarness()
}, 180_000)

afterAll(async () => {
	await harness?.stop()
})

async function savedRows() {
	return harness.database.db
		.select({ item, objectKey: itemImage.objectKey })
		.from(item)
		.leftJoin(itemImage, eq(itemImage.itemId, item.id))
		.where(eq(item.userId, harness.userId))
		.orderBy(item.imageIndex)
}

describe("saving from a page with the extension", () => {
	test("the right-clicked carousel image is saved to Inbox, with its thumbnail and a toast", async () => {
		const page = await harness.context.newPage()
		await page.goto(post_url)
		await saveFromMenu(harness, page, "#second", null)

		const rows = await savedRows()
		expect(rows).toHaveLength(1)
		expect(rows[0]?.item).toMatchObject({
			folderId: null,
			imageIndex: 2,
			savedVia: "extension",
			previewStatus: "ready",
		})
		const [post] = await harness.database.db
			.select()
			.from(sourcePost)
			.where(eq(sourcePost.userId, harness.userId))
		expect(post).toMatchObject({ platform: "instagram", authorHandle: "hyve.e2e" })

		// The thumbnail reached storage under the user's prefix.
		const key = rows[0]?.objectKey
		expect(key).toStartWith(`u/${harness.userId}/`)
		await harness.storage.client.send(new HeadObjectCommand({ Bucket: "hyve-e2e", Key: key! }))

		const toasts = await toastsShown(harness)
		expect(toasts.map((toast) => toast.kind)).toEqual(["saving", "saved"])
		expect(toasts.at(-1)?.result?.status).toBe("saved")
		await page.close()
	}, 60_000)

	test("saving the same image again says it is already saved and adds nothing", async () => {
		const page = await harness.context.newPage()
		await page.goto(post_url)
		await saveFromMenu(harness, page, "#second", null)
		expect(await savedRows()).toHaveLength(1)
		expect((await toastsShown(harness)).at(-1)?.result?.status).toBe("already_saved")
		await page.close()
	}, 60_000)

	test("another image of the same post goes to the chosen folder as its own item", async () => {
		const folder = await createFolder(harness.database.db, harness.userId, { name: "UI" })
		const page = await harness.context.newPage()
		await page.goto(post_url)
		await saveFromMenu(harness, page, "#first", folder.id)

		const rows = await savedRows()
		expect(rows.map((row) => [row.item.imageIndex, row.item.folderId])).toEqual([
			[1, folder.id],
			[2, null],
		])
		expect(new Set(rows.map((row) => row.item.sourcePostId)).size).toBe(1)
		await page.close()
	}, 60_000)

	test("the saved items show in the signed-in app", async () => {
		const page = await harness.context.newPage()
		await page.goto(`${app_url}/inbox`)
		await page.locator("main img").first().waitFor({ timeout: 20_000 })
		expect(await page.locator("main img").count()).toBeGreaterThanOrEqual(1)

		const [in_folder] = await harness.database.db
			.select({ folderId: item.folderId })
			.from(item)
			.where(and(eq(item.userId, harness.userId), eq(item.imageIndex, 1)))
		await page.goto(`${app_url}/folders/${in_folder!.folderId}`)
		await page.locator("main img").first().waitFor({ timeout: 20_000 })
		await page.close()
	}, 60_000)
})
