"use client"

import { useQueryClient } from "@tanstack/react-query"
import { useState } from "react"
import { toast } from "sonner"

import {
	AlertDialog,
	AlertDialogCancel,
	AlertDialogContent,
	AlertDialogDescription,
	AlertDialogFooter,
	AlertDialogHeader,
	AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { deleteItemAction } from "@/lib/actions/item.actions"

/** Confirms and deletes one item; shared by the details panel and the tile's context menu. */
export function DeleteItemDialog({
	itemId,
	open,
	onOpenChange,
	onDeleted,
}: {
	itemId: string
	open: boolean
	onOpenChange: (open: boolean) => void
	onDeleted?: () => void
}) {
	const query_client = useQueryClient()
	const [pending, setPending] = useState(false)

	async function deleteItem() {
		setPending(true)
		const result = await deleteItemAction(itemId)
		setPending(false)
		if ("error" in result) {
			toast.error(result.error)
			return
		}
		onOpenChange(false)
		onDeleted?.()
		await query_client.invalidateQueries({ queryKey: ["items"] })
		toast.success("Item deleted")
	}

	return (
		<AlertDialog open={open} onOpenChange={onOpenChange}>
			<AlertDialogContent>
				<AlertDialogHeader>
					<AlertDialogTitle>Delete this item?</AlertDialogTitle>
					<AlertDialogDescription>
						The link, its thumbnail, tags and note are removed. This can’t be undone.
					</AlertDialogDescription>
				</AlertDialogHeader>
				<AlertDialogFooter>
					<AlertDialogCancel>Cancel</AlertDialogCancel>
					<Button variant="destructive" disabled={pending} onClick={deleteItem}>
						Delete item
					</Button>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	)
}
