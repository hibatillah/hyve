import { DownloadIcon } from "lucide-react"
import type { Metadata } from "next"

import { DeleteAccountDialog } from "@/components/library/delete-account-dialog"
import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { getAccountSettings } from "@/lib/data/library.data"
import { getSessionUser } from "@/lib/session"

export const metadata: Metadata = { title: "Account" }

export default function AccountSettingsPage() {
	return (
		<LibraryPage title={<PageHeading>Account</PageHeading>}>
			<AccountSettings />
		</LibraryPage>
	)
}

async function AccountSettings() {
	const [counts, user] = await Promise.all([getAccountSettings(), getSessionUser()])
	return (
		<div className="flex max-w-3xl flex-col gap-4">
			<Card>
				<CardHeader className="flex flex-row items-start justify-between gap-4">
					<div className="flex flex-col gap-1">
						<CardTitle>Export your library</CardTitle>
						<CardDescription>
							One JSON file with your folders, tags and every item: link, name, note, description
							and source post. Picture links in it work for 7 days.
						</CardDescription>
					</div>
					<Button variant="outline" render={<a href="/api/v1/export" download />}>
						<DownloadIcon />
						Export
					</Button>
				</CardHeader>
			</Card>
			<Card>
				<CardHeader>
					<CardTitle>Delete your account</CardTitle>
					<CardDescription>
						Removes your {counts.items} items, {counts.folders} folders, every thumbnail and every
						connected app. This can’t be undone, so export first if you want a copy.
					</CardDescription>
				</CardHeader>
				<CardContent>
					<DeleteAccountDialog email={user?.email ?? ""} />
				</CardContent>
			</Card>
		</div>
	)
}
