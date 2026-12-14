"use client"

import { useQueryClient } from "@tanstack/react-query"
import { useRouter } from "next/navigation"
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
	AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import {
	Field,
	FieldContent,
	FieldDescription,
	FieldError,
	FieldLabel,
} from "@/components/ui/field"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select"
import { deleteFolderAction } from "@/lib/actions/folder.actions"

import { folderLabel, type FolderOption } from "./folder-options"

type Destination = "inbox" | "folder"
type SubfolderChoice = "promote" | "delete"

/**
 * Deleting a folder never deletes items: they move to Inbox or to another folder. A parent's
 * subfolders move to the top level, or are deleted too with their items following the same choice.
 */
export function DeleteFolderDialog({
	folder,
	folders,
	onDeleted,
}: {
	folder: { id: string; name: string; itemCount: number; subfolderCount: number }
	folders: FolderOption[]
	onDeleted: () => void
}) {
	const router = useRouter()
	const query_client = useQueryClient()
	const [subfolder_choice, setSubfolderChoice] = useState<SubfolderChoice>("promote")
	const other_folders = folders.filter(
		(option) =>
			option.id !== folder.id && !(subfolder_choice === "delete" && option.parentId === folder.id),
	)
	const [destination, setDestination] = useState<Destination>("inbox")
	const [target, setTarget] = useState<string | null>(other_folders[0]?.id ?? null)
	const [error, setError] = useState<string | null>(null)
	const [deleting, setDeleting] = useState(false)
	const items = other_folders.map((option) => ({ value: option.id, label: folderLabel(option) }))
	const target_valid = other_folders.some((option) => option.id === target)

	async function remove() {
		setDeleting(true)
		const result = await deleteFolderAction({
			folderId: folder.id,
			moveTo: destination === "inbox" ? null : target,
			subfolders: subfolder_choice,
		})
		setDeleting(false)
		if ("error" in result) {
			setError(result.error)
			return
		}
		await query_client.invalidateQueries({ queryKey: ["items"] })
		toast.success(`Deleted “${folder.name}”`)
		onDeleted()
		router.push(destination === "inbox" ? "/inbox" : `/folders/${target}`)
	}

	const item_label = folder.itemCount === 1 ? "1 item is" : `${folder.itemCount} items are`

	return (
		<AlertDialog>
			<AlertDialogTrigger render={<Button type="button" variant="destructive" />}>
				Delete folder…
			</AlertDialogTrigger>
			<AlertDialogContent>
				<AlertDialogHeader>
					<AlertDialogTitle>Delete the folder “{folder.name}”?</AlertDialogTitle>
					<AlertDialogDescription>
						{item_label} in it. The items are moved, never deleted.
					</AlertDialogDescription>
				</AlertDialogHeader>
				{folder.subfolderCount > 0 && (
					<RadioGroup
						value={subfolder_choice}
						onValueChange={(value) => setSubfolderChoice(value as SubfolderChoice)}
						aria-label="Its subfolders"
					>
						<Field orientation="horizontal">
							<RadioGroupItem value="promote" id="delete-folder-promote" />
							<FieldContent>
								<FieldLabel htmlFor="delete-folder-promote">
									Move its{" "}
									{folder.subfolderCount === 1
										? "subfolder"
										: `${folder.subfolderCount} subfolders`}{" "}
									to the top level
								</FieldLabel>
								<FieldDescription>They keep their items.</FieldDescription>
							</FieldContent>
						</Field>
						<Field orientation="horizontal">
							<RadioGroupItem value="delete" id="delete-folder-subfolders" />
							<FieldContent>
								<FieldLabel htmlFor="delete-folder-subfolders">
									Delete the subfolders too
								</FieldLabel>
								<FieldDescription>Their items go where this folder’s items go.</FieldDescription>
							</FieldContent>
						</Field>
					</RadioGroup>
				)}
				<RadioGroup
					value={destination}
					onValueChange={(value) => setDestination(value as Destination)}
				>
					<Field orientation="horizontal">
						<RadioGroupItem value="inbox" id="delete-folder-inbox" />
						<FieldContent>
							<FieldLabel htmlFor="delete-folder-inbox">Move its items to Inbox</FieldLabel>
							<FieldDescription>They wait in Inbox until you file them.</FieldDescription>
						</FieldContent>
					</Field>
					<Field orientation="horizontal">
						<RadioGroupItem
							value="folder"
							id="delete-folder-other"
							disabled={other_folders.length === 0}
						/>
						<FieldContent>
							<FieldLabel htmlFor="delete-folder-other">
								Move its items to another folder
							</FieldLabel>
							{destination === "folder" && (
								<Select items={items} value={target} onValueChange={setTarget}>
									<SelectTrigger className="w-full" aria-label="Folder that takes the items">
										<SelectValue />
									</SelectTrigger>
									<SelectContent>
										{items.map((option) => (
											<SelectItem key={option.value} value={option.value}>
												{option.label}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							)}
						</FieldContent>
					</Field>
				</RadioGroup>
				<p className="text-sm text-muted-foreground">
					The folder’s starting tags are dropped. The tags themselves stay, on the items and in your
					tag list.
				</p>
				{error && <FieldError>{error}</FieldError>}
				<AlertDialogFooter>
					<AlertDialogCancel>Cancel</AlertDialogCancel>
					<Button
						variant="destructive"
						disabled={deleting || (destination === "folder" && !target_valid)}
						onClick={remove}
					>
						{deleting ? "Deleting…" : "Delete folder"}
					</Button>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	)
}
