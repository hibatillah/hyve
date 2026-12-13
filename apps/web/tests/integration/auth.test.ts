import { afterAll, beforeAll, beforeEach, expect, test } from "bun:test"

import { createAuth } from "../../src/lib/auth-config"
import { createDatabase } from "../../src/lib/db/client"
import { inviteUser } from "../../src/lib/invite"
import type { MagicLinkMail, MailSender } from "../../src/lib/mail-types"
import { resetTestDatabase, test_database_url } from "./test-database"

const base_url = "http://localhost:3000"
const sent_mails: MagicLinkMail[] = []
const fake_mail_sender: MailSender = {
	async sendMagicLink(mail) {
		sent_mails.push(mail)
	},
}

let database: ReturnType<typeof createDatabase>
let auth: ReturnType<typeof createAuth>

beforeAll(async () => {
	await resetTestDatabase()
	database = createDatabase(test_database_url)
	auth = createAuth({
		db: database.db,
		mailSender: fake_mail_sender,
		baseURL: base_url,
		secret: "integration-test-secret-0000000000000000",
	})
})

afterAll(async () => {
	await database.pool.end()
})

beforeEach(() => {
	sent_mails.length = 0
})

async function requestMagicLink(email: string) {
	return auth.handler(
		new Request(`${base_url}/api/auth/sign-in/magic-link`, {
			method: "POST",
			headers: { "content-type": "application/json", origin: base_url },
			body: JSON.stringify({ email, callbackURL: "/" }),
		}),
	)
}

test("an invited user signs in with a magic link", async () => {
	await inviteUser(auth, "bib@example.com", "Bib")

	const request_response = await requestMagicLink("bib@example.com")
	expect(request_response.status).toBe(200)
	expect(sent_mails).toHaveLength(1)
	expect(sent_mails[0]?.email).toBe("bib@example.com")

	const verify_response = await auth.handler(new Request(sent_mails[0]!.url))
	expect(verify_response.status).toBe(302)
	expect(verify_response.headers.get("location")).toBe(`${base_url}/`)
	expect(verify_response.headers.get("set-cookie")).toContain("better-auth.session_token=")
})

test("a magic link works only once", async () => {
	await inviteUser(auth, "once@example.com", "Once")
	await requestMagicLink("once@example.com")
	const link = sent_mails[0]!.url

	await auth.handler(new Request(link))
	const second_response = await auth.handler(new Request(link))
	expect(second_response.headers.get("set-cookie") ?? "").not.toContain("session_token=")
	expect(second_response.headers.get("location")).toContain("error=")
})

test("an unknown email gets no mail and no account", async () => {
	const response = await requestMagicLink("stranger@example.com")
	expect(response.status).toBe(200)
	expect(sent_mails).toHaveLength(0)
	const context = await auth.$context
	expect(await context.internalAdapter.findUserByEmail("stranger@example.com")).toBeNull()
})

test("inviting the same email twice keeps one account", async () => {
	const first = await inviteUser(auth, "twice@example.com", "Twice")
	const second = await inviteUser(auth, "Twice@Example.com", "Twice")
	expect(first.created).toBe(true)
	expect(second.created).toBe(false)
	expect(second.user.id).toBe(first.user.id)
})
