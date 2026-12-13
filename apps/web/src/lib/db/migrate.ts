import { fileURLToPath } from "node:url"

import { drizzle } from "drizzle-orm/node-postgres"
import { migrate } from "drizzle-orm/node-postgres/migrator"
import { Pool } from "pg"

import { withVerifiedSsl } from "./connection-string"

export const migrations_folder = fileURLToPath(new URL("../../../drizzle", import.meta.url))

export async function runMigrations(connection_string: string) {
	const pool = new Pool({ connectionString: withVerifiedSsl(connection_string), max: 1 })
	try {
		await migrate(drizzle({ client: pool }), { migrationsFolder: migrations_folder })
	} finally {
		await pool.end()
	}
}

if (import.meta.main) {
	const connection_string = process.env.DATABASE_URL_UNPOOLED ?? process.env.DATABASE_URL
	if (!connection_string) throw new Error("Set DATABASE_URL_UNPOOLED or DATABASE_URL")
	await runMigrations(connection_string)
	console.log("Migrations applied")
}
