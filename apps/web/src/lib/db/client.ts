import { drizzle } from "drizzle-orm/node-postgres"
import { Pool } from "pg"

import * as schema from "./schema"

export function createDatabase(connection_string: string) {
	const pool = new Pool({ connectionString: connection_string })
	return { pool, db: drizzle({ client: pool, schema }) }
}

export type Database = ReturnType<typeof createDatabase>["db"]
