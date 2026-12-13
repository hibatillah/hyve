import "server-only"
import { Resend } from "resend"

import type { MailSender } from "@/lib/mail-types"

export function createResendMailSender(api_key: string, from: string): MailSender {
	const resend = new Resend(api_key)
	return {
		async sendMagicLink({ email, url }) {
			const { error } = await resend.emails.send({
				from,
				to: email,
				subject: "Sign in to Hyve",
				text: `Open this link to sign in to Hyve. It works once and expires in 5 minutes.\n\n${url}`,
			})
			if (error) throw new Error(`Resend failed: ${error.message}`)
		},
	}
}
