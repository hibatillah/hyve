import { expect, test } from "bun:test"
import { readdir } from "node:fs/promises"
import { join } from "node:path"

import { sourceAppOf } from "./source-apps"

test("finds the app from the host, ignoring www, m and mobile", () => {
	expect(sourceAppOf("x.com")?.name).toBe("X")
	expect(sourceAppOf("mobile.twitter.com")?.name).toBe("X")
	expect(sourceAppOf("www.instagram.com")?.name).toBe("Instagram")
	expect(sourceAppOf("vm.tiktok.com")?.name).toBe("TikTok")
	expect(sourceAppOf("m.youtube.com")?.name).toBe("YouTube")
})

test("an ordinary website has no app", () => {
	expect(sourceAppOf("example.com")).toBeNull()
	// A host that only ends in the same letters is not the app.
	expect(sourceAppOf("notx.com")).toBeNull()
})

test("every logo is a file in public/brands", async () => {
	const files = new Set(await readdir(join(import.meta.dir, "../../public/brands")))
	for (const host of [
		"x.com",
		"instagram.com",
		"tiktok.com",
		"threads.net",
		"youtube.com",
		"pinterest.com",
		"dribbble.com",
		"behance.net",
		"figma.com",
		"github.com",
	]) {
		const app = sourceAppOf(host)
		expect(files.has(app!.logo.replace("/brands/", ""))).toBe(true)
	}
})
