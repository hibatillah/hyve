import type { Metadata } from "next"
import Link from "next/link"

import { LegalPage } from "@/components/legal/legal-page"

export const metadata: Metadata = { title: "Terms of use" }

// Bracketed parts are for Bib to fill in before relatives use Hyve; nothing here is legal advice.
export default function TermsPage() {
	return (
		<LegalPage title="Terms of use" current="terms" updated="[DATE]">
			<h2>Using Hyve</h2>
			<p>
				Hyve is offered to people [OWNER NAME] invites. Sign-up is closed; you need an invitation to
				save items.
			</p>
			<h2>What you save</h2>
			<p>
				You are responsible for the links and images you save. Saving a link does not give you
				rights to the content behind it.
			</p>
			<h2>Availability</h2>
			<p>
				Hyve is provided as is, on Vercel and Neon free plans, without uptime guarantees.
				Descriptions depend on Google’s daily request limits and can take a day or more.
			</p>
			<h2>Ending your account</h2>
			<p>
				You can delete your account at any time in Settings › Account. [OWNER NAME] may close
				accounts that [REASONS].
			</p>
			<h2>Changes</h2>
			<p>These terms may change. [HOW CHANGES ARE ANNOUNCED].</p>
			<hr className="my-7" />
			<p className="text-[13px]! text-muted-foreground">
				Questions: [CONTACT EMAIL] · See also the{" "}
				<Link href="/privacy" className="underline">
					Privacy policy
				</Link>
				.
			</p>
		</LegalPage>
	)
}
