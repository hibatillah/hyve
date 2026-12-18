import type { Metadata } from "next"
import { Suspense } from "react"

import { LibraryPage } from "@/components/library/library-page"
import { Skeleton } from "@/components/ui/skeleton"

import { AccountSettings } from "./_sections/account"
import { DescriptionSettings } from "./_sections/descriptions"
import { ExtensionSettings } from "./_sections/extension"
import { ImportSettings } from "./_sections/import"
import { McpSettings } from "./_sections/mcp"

export const metadata: Metadata = { title: "Settings" }

export default function SettingsPage() {
	return (
		<LibraryPage title="Settings" fallback={null}>
			<div className="mx-auto flex w-full max-w-3xl flex-col divide-y">
				<SettingsSection
					id="extension"
					title="Browser extension"
					description="Save posts and pages to Hyve from the right-click menu in Chrome or Edge."
				>
					<ExtensionSettings />
				</SettingsSection>
				<SettingsSection
					id="descriptions"
					title="Descriptions"
					description="Hyve looks at each saved image and writes a title, a short description and tags that fit its folder. New saves are described right away; the rest wait for the daily run."
				>
					<DescriptionSettings />
				</SettingsSection>
				<SettingsSection
					id="mcp"
					title="MCP"
					description="Let coding agents and other MCP clients search your library, list folders and tags, and save links."
				>
					<McpSettings />
				</SettingsSection>
				<SettingsSection
					id="import"
					title="Import"
					description="Bring in the posts you saved on Instagram, sorted into your folders."
				>
					<ImportSettings />
				</SettingsSection>
				<SettingsSection
					id="account"
					title="Account"
					description="Take a copy of everything you saved, or delete your account."
				>
					<AccountSettings />
				</SettingsSection>
			</div>
		</LibraryPage>
	)
}

/** One part of the settings page; its content streams in on its own, so a slow part waits alone. */
function SettingsSection({
	id,
	title,
	description,
	children,
}: {
	id: string
	title: string
	description: string
	children: React.ReactNode
}) {
	return (
		<section
			id={id}
			aria-labelledby={`${id}-heading`}
			className="flex scroll-mt-6 flex-col gap-5 py-10 first:pt-2 last:pb-0"
		>
			<div className="flex flex-col gap-1.5">
				<h2 id={`${id}-heading`} className="text-lg/7 font-semibold tracking-tight">
					{title}
				</h2>
				{description && <p className="max-w-prose text-sm text-muted-foreground">{description}</p>}
			</div>
			<Suspense fallback={<Skeleton className="h-40 rounded-xl" />}>{children}</Suspense>
		</section>
	)
}
