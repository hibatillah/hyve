import type { Metadata } from "next"

import { Gallery } from "@/components/library/gallery"
import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { getFirstItemPage, getSidebarData } from "@/lib/data/library.data"

export const metadata: Metadata = { title: "Inbox" }

export default function InboxPage() {
	return (
		<LibraryPage title={<PageHeading>Inbox</PageHeading>}>
			<p className="-mt-2 text-sm text-muted-foreground">
				Items saved without a folder land here. Pick a folder for each one from its details.
			</p>
			<InboxItems />
		</LibraryPage>
	)
}

async function InboxItems() {
	const [page, sidebar] = await Promise.all([
		getFirstItemPage({ kind: "inbox" }, []),
		getSidebarData(),
	])
	return (
		<Gallery
			scope={{ scope: "inbox" }}
			tagIds={[]}
			initialPage={page}
			folders={sidebar.folders}
			emptyMessage="Inbox is empty. Everything has a folder."
		/>
	)
}
