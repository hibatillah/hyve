import { expect, test } from "bun:test"

import { chooseMailSender } from "./mail-sender-choice"

test("uses Resend when the key and sender are set", () => {
	expect(
		chooseMailSender({
			resendApiKey: "re_x",
			mailFrom: "Hyve <a@b.c>",
			appUrl: "https://hyve.app",
		}),
	).toBe("resend")
})

test("prints links for a localhost app without Resend, in dev or a local production build", () => {
	expect(chooseMailSender({ appUrl: "http://localhost:3000" })).toBe("console")
	expect(chooseMailSender({ appUrl: "http://127.0.0.1:3000" })).toBe("console")
})

test("refuses to print links on a deployed host", () => {
	expect(chooseMailSender({ appUrl: "https://hyve-abc.vercel.app" })).toBe("missing")
})

test("needs both the key and the sender address", () => {
	expect(chooseMailSender({ resendApiKey: "re_x", appUrl: "https://hyve.app" })).toBe("missing")
})
