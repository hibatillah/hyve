// Usage: bun run db:invite <email> [name]
import { createAuth } from "../src/lib/auth-config"
import { createDatabase } from "../src/lib/db/client"
import { inviteUser } from "../src/lib/invite"
import { consoleMailSender } from "../src/lib/mail-console"

const [email, name = email?.split("@")[0]] = process.argv.slice(2)
if (!email || !name) {
	console.error("Usage: bun run db:invite <email> [name]")
	process.exit(1)
}

const connection_string = process.env.DATABASE_URL
const secret = process.env.BETTER_AUTH_SECRET
const base_url = process.env.BETTER_AUTH_URL
if (!connection_string || !secret || !base_url) {
	console.error("Set DATABASE_URL, BETTER_AUTH_SECRET and BETTER_AUTH_URL")
	process.exit(1)
}

const { db, pool } = createDatabase(connection_string)
const auth = createAuth({ db, mailSender: consoleMailSender, baseURL: base_url, secret })
const { user, created } = await inviteUser(auth, email, name)
console.log(created ? `Invited ${user.email}` : `${user.email} already has an account`)
await pool.end()
