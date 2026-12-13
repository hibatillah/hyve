// Config for `bun run auth:generate` only: the CLI needs the plugin list, not a live database.
import { createAuth } from "../src/lib/auth-config"
import type { Database } from "../src/lib/db/client"
import { consoleMailSender } from "../src/lib/mail-console"

export const auth = createAuth({
	db: {} as Database,
	mailSender: consoleMailSender,
	baseURL: "http://localhost:3000",
	secret: "schema-generation-only-secret-000000000",
})
