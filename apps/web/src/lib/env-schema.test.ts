import { expect, test } from "bun:test"

import { parseEnvironment } from "./env-schema"

const valid = {
	DATABASE_URL: "postgres://hyve:hyve@localhost:5433/hyve",
	BETTER_AUTH_SECRET: "a".repeat(32),
	BETTER_AUTH_URL: "http://localhost:3000",
	AWS_ENDPOINT_URL_S3: "http://localhost:9000",
	AWS_REGION: "us-east-1",
	AWS_ACCESS_KEY_ID: "hyve",
	AWS_SECRET_ACCESS_KEY: "secret",
	S3_BUCKET: "hyve",
}

test("accepts the required variables and leaves later ones optional", () => {
	const environment = parseEnvironment(valid)
	expect(environment.NODE_ENV).toBe("development")
	expect(environment.RESEND_API_KEY).toBeUndefined()
})

test("names every missing or invalid variable", () => {
	expect(() =>
		parseEnvironment({ ...valid, DATABASE_URL: "not a url", BETTER_AUTH_SECRET: "short" }),
	).toThrow(/DATABASE_URL[\s\S]*BETTER_AUTH_SECRET/)
})

test("requires the storage settings", () => {
	const { S3_BUCKET: _bucket, ...without_bucket } = valid
	expect(() => parseEnvironment(without_bucket)).toThrow(/S3_BUCKET/)
})
