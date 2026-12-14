import { drizzle } from "drizzle-orm/node-postgres"
import { Pool } from "pg"

import { withVerifiedSsl } from "./connection-string"
import * as schema from "./schema"

export function createDatabase(connection_string: string) {
	const pool = new Pool({ connectionString: withVerifiedSsl(connection_string) })
	return { pool, db: drizzle({ client: pool, schema }) }
}

export type Database = ReturnType<typeof createDatabase>["db"]

/** The database or an open transaction; services that may run inside one accept either. */
export type Executor = Database | Parameters<Parameters<Database["transaction"]>[0]>[0]
