import { Client } from "pg"

import { runMigrations } from "../../src/lib/db/migrate"

export const test_database_url =
	process.env.TEST_DATABASE_URL ?? "postgres://hyve:hyve@localhost:5433/hyve_test"

/** Drops and recreates the test database, then applies every migration. */
export async function resetTestDatabase() {
	await resetDatabase(test_database_url)
}

/** Drops and recreates the database named in the URL, then applies every migration. */
export async function resetDatabase(database_url: string) {
	const url = new URL(database_url)
	const database_name = url.pathname.slice(1)
	const admin_url = new URL(database_url)
	admin_url.pathname = "/postgres"
	const admin = new Client({ connectionString: admin_url.toString() })
	await admin.connect()
	await admin.query(`DROP DATABASE IF EXISTS "${database_name}" WITH (FORCE)`)
	await admin.query(`CREATE DATABASE "${database_name}"`)
	await admin.end()
	await runMigrations(database_url)
}
