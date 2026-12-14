"use client"

import { useRouter } from "next/navigation"
import { useState } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
} from "@/components/ui/dialog"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select"
import { Textarea } from "@/components/ui/textarea"
import { createFolderAction, updateFolderAction } from "@/lib/actions/folder.actions"

import { DeleteFolderDialog } from "./delete-folder-dialog"
import type { FolderOption } from "./folder-options"
import { TagListInput } from "./tag-list-input"

export type EditableFolder = {
	id: string
	name: string
	description: string | null
	startingTags: string[]
	itemCount: number
	parentId: string | null
	subfolderCount: number
}

const top_level_value = "top-level"

/** Creates a folder, or edits one when `folder` is given (with a way to delete it). */
export function FolderDialog({
	folder,
	folders = [],
	defaultParentId = null,
	trigger,
}: {
	folder?: EditableFolder
	folders?: FolderOption[]
	/** For "New subfolder" on a parent folder's page. */
	defaultParentId?: string | null
	trigger: React.ReactElement
}) {
	const router = useRouter()
	const [open, setOpen] = useState(false)
	const [name, setName] = useState("")
	const [description, setDescription] = useState("")
	const [starting_tags, setStartingTags] = useState<string[]>([])
	const [parent_value, setParentValue] = useState<string>(top_level_value)
	// Only top-level folders can hold subfolders, and a folder with subfolders stays top-level.
	const parent_items = [
		{ value: top_level_value, label: "Nothing (top level)" },
		...folders
			.filter((option) => !option.parentId && option.id !== folder?.id)
			.map((option) => ({ value: option.id, label: option.name })),
	]
	const can_have_parent = (folder?.subfolderCount ?? 0) === 0
	const [error, setError] = useState<string | null>(null)
	const [saving, setSaving] = useState(false)

	function changeOpen(next: boolean) {
		setOpen(next)
		if (next) {
			setName(folder?.name ?? "")
			setDescription(folder?.description ?? "")
			setStartingTags(folder?.startingTags ?? [])
			setParentValue((folder ? folder.parentId : defaultParentId) ?? top_level_value)
			setError(null)
		}
	}

	async function submit(event: React.FormEvent<HTMLFormElement>) {
		event.preventDefault()
		setSaving(true)
		const input = {
			name,
			description,
			startingTags: starting_tags,
			parentId: parent_value === top_level_value ? null : parent_value,
		}
		const result = folder
			? await updateFolderAction(folder.id, input)
			: await createFolderAction(input)
		setSaving(false)
		if ("error" in result) {
			setError(result.error)
			return
		}
		setOpen(false)
		toast.success(folder ? "Folder saved" : "Folder created")
		router.refresh()
		if (!folder && result.data) router.push(`/folders/${result.data.id}`)
	}

	return (
		<Dialog open={open} onOpenChange={changeOpen}>
			<DialogTrigger render={trigger} />
			<DialogContent>
				<form onSubmit={submit} className="flex flex-col gap-6">
					<DialogHeader>
						<DialogTitle>{folder ? "Edit folder" : "New folder"}</DialogTitle>
						<DialogDescription>
							The description and starting tags will guide automatic descriptions and tags.
						</DialogDescription>
					</DialogHeader>
					<FieldGroup>
						<Field data-invalid={error ? true : undefined}>
							<FieldLabel htmlFor="folder-name">Name</FieldLabel>
							<Input
								id="folder-name"
								required
								maxLength={60}
								value={name}
								onChange={(event) => setName(event.target.value)}
								aria-invalid={error ? true : undefined}
							/>
							<FieldError>{error}</FieldError>
						</Field>
						<Field>
							<FieldLabel>Inside</FieldLabel>
							<Select
								items={parent_items}
								value={parent_value}
								disabled={!can_have_parent}
								onValueChange={(value) => setParentValue(value ?? top_level_value)}
							>
								<SelectTrigger className="w-full" aria-label="Parent folder">
									<SelectValue />
								</SelectTrigger>
								<SelectContent>
									{parent_items.map((option) => (
										<SelectItem key={option.value} value={option.value}>
											{option.label}
										</SelectItem>
									))}
								</SelectContent>
							</Select>
							<FieldDescription>
								{can_have_parent
									? "Folders go two levels deep, such as K-pop › TWICE."
									: "This folder has subfolders, so it stays at the top level."}
							</FieldDescription>
						</Field>
						<Field>
							<FieldLabel htmlFor="folder-description">Description</FieldLabel>
							<Textarea
								id="folder-description"
								rows={3}
								maxLength={1000}
								value={description}
								placeholder="What you save here, and what to notice about it"
								onChange={(event) => setDescription(event.target.value)}
							/>
							<FieldDescription>Used as context for AI descriptions and tags.</FieldDescription>
						</Field>
						<Field>
							<FieldLabel htmlFor="folder-starting-tags">Starting tags</FieldLabel>
							<TagListInput
								id="folder-starting-tags"
								value={starting_tags}
								onChange={setStartingTags}
							/>
							<FieldDescription>
								Tags are shared, so other folders can use them too.
							</FieldDescription>
						</Field>
					</FieldGroup>
					<DialogFooter className="sm:justify-between">
						{folder ? (
							<DeleteFolderDialog
								folder={folder}
								folders={folders}
								onDeleted={() => setOpen(false)}
							/>
						) : (
							<span />
						)}
						<div className="flex gap-2">
							<Button type="button" variant="outline" onClick={() => setOpen(false)}>
								Cancel
							</Button>
							<Button type="submit" disabled={saving}>
								{saving ? "Saving…" : "Save"}
							</Button>
						</div>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	)
}
