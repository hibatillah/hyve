import { expect, test } from "bun:test"

import { extensionIdFromKey } from "./extension-id"
import { buildManifest } from "./manifest"

test("lists the Hyve origin, each site and its image hosts", () => {
	const manifest = buildManifest({
		hyveUrl: "http://localhost:3000/",
		version: "0.1.0",
		key: "KEY",
	})
	expect(manifest.host_permissions).toContain("http://localhost:3000/*")
	expect(manifest.host_permissions).toContain("https://pbs.twimg.com/*")
	expect(manifest.externally_connectable.matches).toEqual(["http://localhost:3000/*"])
	expect(manifest.content_scripts.map((script) => script.js[0])).toEqual([
		"content-x.js",
		"content-instagram.js",
		"content-tiktok.js",
	])
})

test("derives the id Chrome gives an extension from its public key", async () => {
	// Expected value computed separately: SHA-256("hyve"), first 32 hex digits mapped 0-f to a-p.
	expect(await extensionIdFromKey(btoa("hyve"))).toBe("kbockdjkcbgphjeiiopgbggfknhdgaep")
})
