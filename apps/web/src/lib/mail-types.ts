export type MagicLinkMail = { email: string; url: string }

export interface MailSender {
	sendMagicLink(mail: MagicLinkMail): Promise<void>
}
