import { expect, test } from "bun:test"

import { withVerifiedSsl } from "./connection-string"

test("upgrades Neon's sslmode=require to verify-full and keeps other parameters", () => {
	const result = new URL(
		withVerifiedSsl(
			"postgresql://user:pass@ep-x.neon.tech/db?sslmode=require&channel_binding=require",
		),
	)
	expect(result.searchParams.get("sslmode")).toBe("verify-full")
	expect(result.searchParams.get("channel_binding")).toBe("require")
	expect(result.password).toBe("pass")
})

test("leaves a local URL without sslmode unchanged", () => {
	expect(withVerifiedSsl("postgres://hyve:hyve@localhost:5433/hyve")).toBe(
		"postgres://hyve:hyve@localhost:5433/hyve",
	)
})

test("keeps sslmode=disable as it is", () => {
	expect(withVerifiedSsl("postgres://a:b@localhost/db?sslmode=disable")).toContain(
		"sslmode=disable",
	)
})
