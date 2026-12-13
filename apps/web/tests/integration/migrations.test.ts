import { afterAll, beforeAll, expect, test } from "bun:test"

import { Client } from "pg"

import { resetTestDatabase, test_database_url } from "./test-database"

const client = new Client({ connectionString: test_database_url })

beforeAll(async () => {
	await resetTestDatabase()
	await client.connect()
})

afterAll(async () => {
	await client.end()
})

test("migrations create the vector extension on an empty database", async () => {
	const { rows } = await client.query("select extname from pg_extension where extname = 'vector'")
	expect(rows).toHaveLength(1)
})

test("migrations create the Better Auth tables", async () => {
	const { rows } = await client.query(
		"select table_name from information_schema.tables where table_schema = 'public' order by table_name",
	)
	const table_names = rows.map((row) => row.table_name)
	expect(table_names).toEqual(
		expect.arrayContaining(["account", "session", "user", "verification"]),
	)
})

test("migrations can run twice without failing", async () => {
	const { runMigrations } = await import("../../src/lib/db/migrate")
	await runMigrations(test_database_url)
})
