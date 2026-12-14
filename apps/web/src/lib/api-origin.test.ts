import { expect, test } from "bun:test"

import { isAllowedOrigin } from "./api-origin"

const allowed = {
	appUrl: "https://hyve.example.com/",
	extensionId: "abcdefghijklmnopabcdefghijklmnop",
}

test("accepts the app and the Hyve extension", () => {
	expect(isAllowedOrigin("https://hyve.example.com", allowed)).toBe(true)
	expect(isAllowedOrigin("chrome-extension://abcdefghijklmnopabcdefghijklmnop", allowed)).toBe(true)
})

test("refuses other sites, other extensions and a missing origin", () => {
	expect(isAllowedOrigin("https://evil.example.com", allowed)).toBe(false)
	expect(isAllowedOrigin("chrome-extension://otherotherotherotherotherotherot", allowed)).toBe(
		false,
	)
	expect(isAllowedOrigin(null, allowed)).toBe(false)
	expect(isAllowedOrigin("chrome-extension://undefined", { appUrl: allowed.appUrl })).toBe(false)
})
