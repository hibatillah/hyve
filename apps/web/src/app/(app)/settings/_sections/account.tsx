import { DownloadIcon } from "lucide-react"

import { DeleteAccountDialog } from "@/components/library/delete-account-dialog"
import { Button } from "@/components/ui/button"
import {
	Card,
	CardAction,
	CardContent,
	CardDescription,
	CardHeader,
	CardTitle,
} from "@/components/ui/card"
import { getAccountSettings } from "@/lib/data/library.data"
import { getSessionUser } from "@/lib/session"

export async function AccountSettings() {
	const [counts, user] = await Promise.all([getAccountSettings(), getSessionUser()])
	return (
		<div className="flex flex-col gap-4">
			<Card>
				<CardHeader>
					<CardTitle>Export your library</CardTitle>
					<CardDescription>
						One JSON file with your folders, tags and every item: link, name, note, description and
						source post. Picture links in it work for 7 days.
					</CardDescription>
					<CardAction>
						<Button variant="outline" render={<a href="/api/v1/export" download />}>
							<DownloadIcon />
							Export
						</Button>
					</CardAction>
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
