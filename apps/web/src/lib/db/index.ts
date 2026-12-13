import "server-only"
import { attachDatabasePool } from "@vercel/functions"

import { env } from "@/lib/env"

import { createDatabase } from "./client"

const { pool, db } = createDatabase(env.DATABASE_URL)

// Lets Vercel Fluid compute close idle connections before a function is suspended.
attachDatabasePool(pool)

export { db, pool }
export type { Database } from "./client"
