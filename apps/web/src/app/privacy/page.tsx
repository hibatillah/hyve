import type { Metadata } from "next"
import Link from "next/link"

import { LegalPage } from "@/components/legal/legal-page"

export const metadata: Metadata = { title: "Privacy policy" }

// Bracketed parts are for Bib to fill in before relatives use Hyve; nothing here is legal advice.
export default function PrivacyPage() {
	return (
		<LegalPage title="Privacy policy" current="privacy" updated="[DATE]">
			<h2>What Hyve stores</h2>
			<p>
				Your email address and name, the links you save, a small thumbnail of each, the names,
				notes, tags and descriptions, and the folders you create. Videos are never stored, only a
				thumbnail and the link.
			</p>
			<h2>How descriptions are written</h2>
			<p>
				Each thumbnail, with its folder’s name and description, is sent to Google’s Gemini API (the
				Gemma model) to write a description and pick tags, and the description is sent again to make
				it searchable. [GOOGLE’S RETENTION TERMS FOR THE PLAN IN USE].
			</p>
			<h2>The browser extension</h2>
			<p>
				The extension reads a post only when you save it, or when an imported post waits for its
				picture. It uses your own logins to X, Instagram and TikTok in your browser and sends Hyve
				only the post’s link, text and a small picture.
			</p>
			<h2>Apps you connect</h2>
			<p>
				An app you connect through Hyve’s MCP server can search your library and save links until
				you remove it in Settings › MCP.
			</p>
			<h2>Where data lives</h2>
			<p>
				Items are kept in a Neon Postgres database in [DATABASE REGION]; thumbnails in Neon Object
				Storage in [STORAGE REGION]. The app runs on Vercel. [BACKUP POLICY].
			</p>
			<h2>Your choices</h2>
			<p>
				Export everything or delete your account in Settings › Account. Deleting removes your items,
				thumbnails and connected apps right away.
			</p>
			<hr className="my-7" />
			<p className="text-[13px]! text-muted-foreground">
				Questions: [CONTACT EMAIL] · See also the{" "}
				<Link href="/terms" className="underline">
					Terms
				</Link>
				.
			</p>
		</LegalPage>
	)
}
