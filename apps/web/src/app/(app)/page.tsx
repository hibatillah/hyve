import { Gallery } from "@/components/library/gallery"
import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { ActiveTagFilters, searchParamList } from "@/components/library/tag-filter"
import { getFirstItemPage, getSidebarData } from "@/lib/data/library.data"

export default function AllItemsPage({ searchParams }: PageProps<"/">) {
	return (
		<LibraryPage title={<PageHeading>All items</PageHeading>}>
			<AllItems searchParams={searchParams} />
		</LibraryPage>
	)
}

async function AllItems({ searchParams }: Pick<PageProps<"/">, "searchParams">) {
	const tag_ids = searchParamList((await searchParams).tag)
	const [page, sidebar] = await Promise.all([
		getFirstItemPage({ kind: "all" }, tag_ids),
		getSidebarData(),
	])
	const active_tags = sidebar.tags.filter((tag) => tag_ids.includes(tag.id))
	return (
		<>
			<ActiveTagFilters basePath="/" tags={active_tags} />
			<Gallery
				scope={{ scope: "all" }}
				tagIds={tag_ids}
				initialPage={page}
				folders={sidebar.folders}
				emptyMessage={
					tag_ids.length > 0
						? "No items have all of these tags."
						: "Nothing saved yet. Use Add link to save your first page."
				}
			/>
		</>
	)
}
