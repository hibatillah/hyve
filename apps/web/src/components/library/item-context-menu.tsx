"use client"

import { useQueryClient } from "@tanstack/react-query"
import { ExternalLinkIcon, FolderInputIcon, PanelRightIcon, Trash2Icon } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"

import {
	ContextMenu,
	ContextMenuContent,
	ContextMenuItem,
	ContextMenuRadioGroup,
	ContextMenuRadioItem,
	ContextMenuSeparator,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu"
import { moveItemAction } from "@/lib/actions/item.actions"
import type { GalleryItem } from "@/lib/services/items"

import { DeleteItemDialog } from "./delete-item-dialog"
import { type FolderOption, folderSelectItems, inbox_value, toFolderId } from "./folder-options"

/** Right-click menu on a tile: open details or the original, move to a folder, delete. */
export function ItemContextMenu({
	item,
	folders,
	onOpenDetails,
	children,
}: {
	item: GalleryItem
	folders: FolderOption[]
	onOpenDetails: () => void
	children: React.ReactNode
}) {
	const query_client = useQueryClient()
	const [delete_open, setDeleteOpen] = useState(false)
	const folder_items = folderSelectItems(folders)

	async function moveTo(value: string) {
		const folder_id = toFolderId(value)
		if (folder_id === item.folderId) return
		const result = await moveItemAction({ itemId: item.id, folderId: folder_id })
		if ("error" in result) {
			toast.error(result.error)
			return
		}
		await query_client.invalidateQueries({ queryKey: ["items"] })
		const name = folder_items.find((option) => option.value === value)?.label
		toast.success(`Moved to ${name}`)
	}

	return (
		<>
			<ContextMenu>
				<ContextMenuTrigger render={<div />}>{children}</ContextMenuTrigger>
				<ContextMenuContent className="w-52">
					<ContextMenuItem onClick={onOpenDetails}>
						<PanelRightIcon />
						Details
					</ContextMenuItem>
					<ContextMenuItem onClick={() => window.open(item.url, "_blank", "noopener,noreferrer")}>
						<ExternalLinkIcon />
						Open original
					</ContextMenuItem>
					<ContextMenuSeparator />
					<ContextMenuSub>
						<ContextMenuSubTrigger>
							<FolderInputIcon />
							Move to
						</ContextMenuSubTrigger>
						<ContextMenuSubContent className="max-h-80 overflow-y-auto">
							<ContextMenuRadioGroup
								value={item.folderId ?? inbox_value}
								onValueChange={(value: string) => moveTo(value)}
							>
								{folder_items.map((option) => (
									<ContextMenuRadioItem key={option.value} value={option.value} closeOnClick>
										{option.label}
									</ContextMenuRadioItem>
								))}
							</ContextMenuRadioGroup>
						</ContextMenuSubContent>
					</ContextMenuSub>
					<ContextMenuSeparator />
					<ContextMenuItem variant="destructive" onClick={() => setDeleteOpen(true)}>
						<Trash2Icon />
						Delete
					</ContextMenuItem>
				</ContextMenuContent>
			</ContextMenu>
			<DeleteItemDialog itemId={item.id} open={delete_open} onOpenChange={setDeleteOpen} />
		</>
	)
}
