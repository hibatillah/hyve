import type { Metadata } from "next"

import { InstagramImport } from "@/components/library/instagram-import"
import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { getImportSettings, getSidebarData } from "@/lib/data/library.data"

export const metadata: Metadata = { title: "Import" }

export default function ImportSettingsPage() {
	return (
		<LibraryPage title={<PageHeading>Import</PageHeading>}>
			<ImportSettings />
		</LibraryPage>
	)
}

async function ImportSettings() {
	const [{ folders }, { mappings, sync }] = await Promise.all([
		getSidebarData(),
		getImportSettings(),
	])
	return <InstagramImport folders={folders} savedMappings={mappings} sync={sync} />
}
