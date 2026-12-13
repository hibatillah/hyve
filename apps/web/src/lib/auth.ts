import "server-only"

import { createAuth } from "@/lib/auth-config"
import { db } from "@/lib/db"
import { env } from "@/lib/env"
import { createResendMailSender } from "@/lib/mail"
import { consoleMailSender } from "@/lib/mail-console"
import type { MailSender } from "@/lib/mail-types"

function pickMailSender(): MailSender {
	if (env.RESEND_API_KEY && env.MAIL_FROM) {
		return createResendMailSender(env.RESEND_API_KEY, env.MAIL_FROM)
	}
	if (env.NODE_ENV === "production") {
		return {
			async sendMagicLink() {
				throw new Error("RESEND_API_KEY and MAIL_FROM must be set to send magic links")
			},
		}
	}
	return consoleMailSender
}

export const auth = createAuth({
	db,
	mailSender: pickMailSender(),
	baseURL: env.BETTER_AUTH_URL,
	secret: env.BETTER_AUTH_SECRET,
	trustedOrigins: env.EXTENSION_ID ? [`chrome-extension://${env.EXTENSION_ID}`] : [],
})
