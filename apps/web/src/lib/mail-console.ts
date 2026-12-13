import type { MailSender } from "@/lib/mail-types"

/** Prints the link to the server log. Used in development before a Resend key exists. */
export const consoleMailSender: MailSender = {
	async sendMagicLink({ email, url }) {
		console.log(`[hyve] magic link for ${email}: ${url}`)
	},
}
