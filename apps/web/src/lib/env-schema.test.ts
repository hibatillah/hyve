import { expect, test } from "bun:test"

import { parseEnvironment } from "./env-schema"

const valid = {
	DATABASE_URL: "postgres://hyve:hyve@localhost:5433/hyve",
	BETTER_AUTH_SECRET: "a".repeat(32),
	BETTER_AUTH_URL: "http://localhost:3000",
}

test("accepts the phase 0 variables and leaves later ones optional", () => {
	const environment = parseEnvironment(valid)
	expect(environment.NODE_ENV).toBe("development")
	expect(environment.RESEND_API_KEY).toBeUndefined()
})

test("names every missing or invalid variable", () => {
	expect(() =>
		parseEnvironment({ ...valid, DATABASE_URL: "not a url", BETTER_AUTH_SECRET: "short" }),
	).toThrow(/DATABASE_URL[\s\S]*BETTER_AUTH_SECRET/)
})
