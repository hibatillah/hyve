export type MailSenderChoice = "resend" | "console" | "missing"

const local_hosts = new Set(["localhost", "127.0.0.1", "[::1]"])

/** Resend when configured; otherwise print links only for a localhost app, never on a deployed host. */
export function chooseMailSender(settings: {
	resendApiKey?: string
	mailFrom?: string
	appUrl: string
}): MailSenderChoice {
	if (settings.resendApiKey && settings.mailFrom) return "resend"
	return local_hosts.has(new URL(settings.appUrl).hostname) ? "console" : "missing"
}
