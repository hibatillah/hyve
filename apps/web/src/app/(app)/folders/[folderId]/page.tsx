import { FolderPlusIcon, PencilIcon } from "lucide-react"
import { notFound } from "next/navigation"

import { FolderCard } from "@/components/library/folder-card"
import { FolderDialog } from "@/components/library/folder-dialog"
import { Gallery } from "@/components/library/gallery"
import { LibraryPage } from "@/components/library/library-page"
import { OwnItemsToggle } from "@/components/library/own-items-toggle"
import { searchParamList, TagChips } from "@/components/library/tag-filter"
import { Button } from "@/components/ui/button"
import {
	getFirstItemPage,
	getFolderPageData,
	getFolderPeeks,
	getSidebarData,
} from "@/lib/data/library.data"

export default function FolderPage(props: PageProps<"/folders/[folderId]">) {
	return (
		<LibraryPage title={null}>
			<FolderContent {...props} />
		</LibraryPage>
	)
}

function plural(count: number, word: string): string {
	return `${count} ${word}${count === 1 ? "" : "s"}`
}

async function FolderContent({ params, searchParams }: PageProps<"/folders/[folderId]">) {
	const { folderId: folder_id } = await params
	const search = await searchParams
	const tag_ids = searchParamList(search.tag)
	const own_only = search.own === "1"
	const [data, page, sidebar] = await Promise.all([
		getFolderPageData(folder_id),
		getFirstItemPage({ kind: "folder", folderId: folder_id, ownOnly: own_only }, tag_ids),
		getSidebarData(),
	])
	if (!data) notFound()
	const { folder, tags } = data
	const summary = sidebar.folders.find((option) => option.id === folder.id)
	const subfolders = sidebar.folders.filter((option) => option.parentId === folder.id)
	const peeks = subfolders.length > 0 ? await getFolderPeeks() : new Map<string, string[]>()

	return (
		<>
			<h1 className="sr-only">{folder.name}</h1>
			{/* The sidebar shows where this folder sits, so the page keeps only its buttons. */}
			<div className="flex items-center justify-end gap-2">
				{!folder.parentId && (
					<FolderDialog
						folders={sidebar.folders}
						defaultParentId={folder.id}
						trigger={
							<Button variant="outline" size="sm">
								<FolderPlusIcon />
								New subfolder
							</Button>
						}
					/>
				)}
				<FolderDialog
					folder={{
						id: folder.id,
						name: folder.name,
						description: folder.description,
						startingTags: folder.startingTags.map((tag) => tag.name),
						itemCount: summary?.totalItemCount ?? 0,
						parentId: folder.parentId,
						subfolderCount: subfolders.length,
					}}
					folders={sidebar.folders}
					trigger={
						<Button variant="outline" size="sm">
							<PencilIcon />
							Edit folder
						</Button>
					}
				/>
			</div>

			{subfolders.length > 0 && (
				<section aria-label="Subfolders" className="flex flex-col gap-3">
					<ul className="grid grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))] gap-x-4 gap-y-6">
						{subfolders.map((subfolder) => (
							<li key={subfolder.id}>
								<FolderCard
									href={`/folders/${subfolder.id}`}
									name={subfolder.name}
									detail={`${plural(subfolder.itemCount, "item")} · ${plural(subfolder.tagCount, "tag")}`}
									description={subfolder.description}
									thumbnails={peeks.get(subfolder.id) ?? []}
								/>
							</li>
						))}
					</ul>
					<OwnItemsToggle checked={own_only} />
				</section>
			)}

			<TagChips basePath={`/folders/${folder.id}`} tags={tags} activeTagIds={tag_ids} />
			<Gallery
				scope={{ scope: "folder", folderId: folder.id, own: own_only }}
				tagIds={tag_ids}
				initialPage={page}
				folders={sidebar.folders}
				emptyMessage={
					tag_ids.length > 0
						? "No items in this folder have all of these tags."
						: "This folder is empty. Add a link, or move items here from their details."
				}
			/>
		</>
	)
}
