import { afterAll, beforeAll, describe, expect, test } from "bun:test"

import sharp from "sharp"

import { createLinkPreviewer } from "./link-preview"
import { BlockedAddressError, isPrivateAddress, publicFetch } from "./public-fetch"

let server: ReturnType<typeof Bun.serve>
let base_url: string

beforeAll(async () => {
	const png = await sharp({
		create: { width: 1200, height: 900, channels: 3, background: { r: 40, g: 90, b: 200 } },
	})
		.png()
		.toBuffer()
	server = Bun.serve({
		port: 0,
		async fetch(request) {
			const path = new URL(request.url).pathname
			if (path === "/with-image") {
				return html(`<meta property="og:title" content="With image">
					<meta property="og:image" content="/cover.png">`)
			}
			if (path === "/no-image") {
				return html(`<title>Plain page</title><meta name="description" content="Only text">`)
			}
			if (path === "/cover.png")
				return new Response(png, { headers: { "content-type": "image/png" } })
			if (path === "/redirect") return Response.redirect(`${base_url}/no-image`, 302)
			if (path === "/slow") {
				await Bun.sleep(2_000)
				return html("<title>Too late</title>")
			}
			return new Response("missing", { status: 404 })
		},
	})
	base_url = `http://127.0.0.1:${server.port}`
})

afterAll(() => server.stop(true))

function html(body: string) {
	return new Response(`<html><head>${body}</head></html>`, {
		headers: { "content-type": "text/html; charset=utf-8" },
	})
}

const preview = createLinkPreviewer({ pageTimeoutMs: 300, allowPrivateNetwork: true })

describe("isPrivateAddress", () => {
	test.each([
		"127.0.0.1",
		"10.1.2.3",
		"172.20.0.1",
		"192.168.1.1",
		"169.254.169.254",
		"100.64.0.1",
		"0.0.0.0",
		"::1",
		"fd00::1",
		"fe80::1",
		"::ffff:127.0.0.1",
		// new URL() serializes [::ffff:127.0.0.1] in hex.
		"::ffff:7f00:1",
		"::ffff:a9fe:a9fe",
		"::7f00:1",
		"64:ff9b::a00:1",
		"2002:c0a8:101::1",
		"fec0::1",
		"ff02::1",
	])("%s is private", (address) => {
		expect(isPrivateAddress(address)).toBe(true)
	})

	test.each(["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111", "::ffff:808:808", "2002:808:808::1"])(
		"%s is public",
		(address) => {
			expect(isPrivateAddress(address)).toBe(false)
		},
	)
})

describe("publicFetch", () => {
	test("refuses localhost and private addresses", async () => {
		for (const url of [
			`${base_url}/no-image`,
			"http://localhost/",
			"http://[::1]/",
			"http://169.254.169.254/",
			"http://[::ffff:127.0.0.1]/",
			"http://[::ffff:7f00:1]/",
		]) {
			await expect(publicFetch(url, { timeoutMs: 500, maxBytes: 1000 })).rejects.toBeInstanceOf(
				BlockedAddressError,
			)
		}
	})

	test("refuses a name whose DNS answer is private, at connect time", async () => {
		const resolve = async () => [{ address: "127.0.0.1", family: 4 }]
		await expect(
			publicFetch(`http://rebind.example:${server.port}/no-image`, {
				timeoutMs: 1000,
				maxBytes: 10_000,
				resolve,
			}),
		).rejects.toBeInstanceOf(BlockedAddressError)
	})

	test("connects to the address it resolved, without asking DNS again", async () => {
		let lookups = 0
		const resolve = async () => {
			lookups += 1
			return [{ address: "127.0.0.1", family: 4 }]
		}
		const result = await publicFetch(`http://pinned.example:${server.port}/no-image`, {
			timeoutMs: 1000,
			maxBytes: 10_000,
			allowPrivateNetwork: true,
			resolve,
		})
		expect(new TextDecoder().decode(result.body)).toContain("Plain page")
		expect(lookups).toBe(1)
	})

	test("refuses a body over the byte cap", async () => {
		await expect(
			publicFetch(`${base_url}/cover.png`, {
				timeoutMs: 1000,
				maxBytes: 100,
				allowPrivateNetwork: true,
			}),
		).rejects.toThrow(/larger than 100 bytes/)
	})
})

describe("link preview", () => {
	test("turns og:image into a WebP at most 400 px wide", async () => {
		const result = await preview(`${base_url}/with-image`)
		expect(result.title).toBe("With image")
		expect(result.sourceImageUrl).toBe(`${base_url}/cover.png`)
		expect(result.thumbnail).not.toBeNull()
		const metadata = await sharp(result.thumbnail!.body).metadata()
		expect(metadata.format).toBe("webp")
		expect(metadata.width).toBe(400)
		expect(result.thumbnail!.height).toBe(300)
		expect(result.thumbnail!.dominantColor).toMatch(/^#[0-9a-f]{6}$/)
	})

	test("a page without og:image gives a text preview", async () => {
		const result = await preview(`${base_url}/redirect`)
		expect(result).toMatchObject({ title: "Plain page", excerpt: "Only text", thumbnail: null })
	})

	test("a timeout gives an empty preview instead of an error", async () => {
		const result = await preview(`${base_url}/slow`)
		expect(result).toEqual({
			title: null,
			excerpt: null,
			siteName: null,
			sourceImageUrl: null,
			thumbnail: null,
		})
	})

	test("a private address is refused, not saved", async () => {
		await expect(createLinkPreviewer()(`${base_url}/no-image`)).rejects.toBeInstanceOf(
			BlockedAddressError,
		)
	})
})
