import { InstagramImport } from "@/components/library/instagram-import"
import { getImportSettings, getSidebarData } from "@/lib/data/library.data"

export async function ImportSettings() {
	const [{ folders }, { mappings, sync }] = await Promise.all([
		getSidebarData(),
		getImportSettings(),
	])
	return <InstagramImport folders={folders} savedMappings={mappings} sync={sync} />
}
