import { PlusIcon } from "lucide-react"
import type { Metadata } from "next"

import { FolderCard, FolderCardSkeleton } from "@/components/library/folder-card"
import { FolderDialog } from "@/components/library/folder-dialog"
import { LibraryPage } from "@/components/library/library-page"
import { Button } from "@/components/ui/button"
import { getFolderPeeks, getSidebarData } from "@/lib/data/library.data"

export const metadata: Metadata = { title: "Folders" }

export default function FoldersPage() {
	return (
		<LibraryPage
			title="Folders"
			actions={
				<FolderDialog
					trigger={
						<Button size="sm">
							<PlusIcon />
							New folder
						</Button>
					}
				/>
			}
			fallback={<FolderCardsSkeleton />}
		>
			<FolderCards />
		</LibraryPage>
	)
}

const folder_grid = "grid grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))] gap-x-4 gap-y-6"

function FolderCardsSkeleton() {
	return (
		<ul className={folder_grid} aria-busy="true" aria-label="Loading folders">
			{Array.from({ length: 4 }, (_, index) => (
				<li key={index}>
					<FolderCardSkeleton />
				</li>
			))}
		</ul>
	)
}

function plural(count: number, word: string): string {
	return `${count} ${word}${count === 1 ? "" : "s"}`
}

async function FolderCards() {
	const [{ folders, inboxCount }, peeks] = await Promise.all([
		getSidebarData(),
		getFolderPeeks({ rollUp: true }),
	])
	// Subfolders show on their parent's page; here each card stands for a folder and its subfolders.
	const top_level = folders.filter((folder) => folder.parentId === null)
	return (
		<>
			<ul className={folder_grid}>
				{top_level.map((folder) => (
					<li key={folder.id}>
						<FolderCard
							href={`/folders/${folder.id}`}
							name={folder.name}
							detail={[
								plural(folder.totalItemCount, "item"),
								folder.subfolderCount > 0
									? plural(folder.subfolderCount, "subfolder")
									: plural(folder.tagCount, "tag"),
							].join(" · ")}
							description={folder.description}
							thumbnails={peeks.get(folder.id) ?? []}
						/>
					</li>
				))}
				<li>
					<FolderCard
						href="/inbox"
						name="Inbox"
						detail={plural(inboxCount, "item")}
						description="Saved without a folder."
						thumbnails={peeks.get("") ?? []}
					/>
				</li>
				<li>
					<FolderDialog
						trigger={
							<button
								type="button"
								className="flex h-50 w-full items-center justify-center gap-2 rounded-[14px] border border-dashed border-input text-sm text-muted-foreground transition-colors hover:border-foreground/30 hover:text-foreground"
							>
								<PlusIcon className="size-4" aria-hidden="true" />
								New folder
							</button>
						}
					/>
				</li>
			</ul>
		</>
	)
}
