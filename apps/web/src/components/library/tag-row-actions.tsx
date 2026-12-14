"use client"

import { useQueryClient } from "@tanstack/react-query"
import { PencilIcon, Trash2Icon } from "lucide-react"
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
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog"
import {
	Field,
	FieldContent,
	FieldDescription,
	FieldError,
	FieldLabel,
} from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group"
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select"
import { deleteTagAction, renameTagAction } from "@/lib/actions/tag.actions"

type TagRow = { id: string; name: string; itemCount: number }
type Choice = "remove" | "merge" | "retag"

export function TagRowActions({ tag, tags }: { tag: TagRow; tags: TagRow[] }) {
	const [renaming, setRenaming] = useState(false)
	const [deleting, setDeleting] = useState(false)
	return (
		<div className="flex shrink-0 gap-1">
			<Button
				variant="ghost"
				size="icon-sm"
				aria-label={`Rename ${tag.name}`}
				onClick={() => setRenaming(true)}
			>
				<PencilIcon />
			</Button>
			<Button
				variant="ghost"
				size="icon-sm"
				aria-label={`Delete ${tag.name}`}
				onClick={() => setDeleting(true)}
			>
				<Trash2Icon />
			</Button>
			<RenameTagDialog tag={tag} open={renaming} onOpenChange={setRenaming} />
			<DeleteTagDialog tag={tag} tags={tags} open={deleting} onOpenChange={setDeleting} />
		</div>
	)
}

function RenameTagDialog({
	tag,
	open,
	onOpenChange,
}: {
	tag: TagRow
	open: boolean
	onOpenChange: (open: boolean) => void
}) {
	const query_client = useQueryClient()
	const [name, setName] = useState(tag.name)
	const [error, setError] = useState<string | null>(null)
	return (
		<Dialog
			open={open}
			onOpenChange={(next) => {
				onOpenChange(next)
				if (next) {
					setName(tag.name)
					setError(null)
				}
			}}
		>
			<DialogContent>
				<form
					className="flex flex-col gap-6"
					onSubmit={async (event) => {
						event.preventDefault()
						const result = await renameTagAction({ tagId: tag.id, name })
						if ("error" in result) return setError(result.error)
						await query_client.invalidateQueries({ queryKey: ["items"] })
						toast.success("Tag renamed")
						onOpenChange(false)
					}}
				>
					<DialogHeader>
						<DialogTitle>Rename “{tag.name}”</DialogTitle>
						<DialogDescription>Every item with this tag shows the new name.</DialogDescription>
					</DialogHeader>
					<Field data-invalid={error ? true : undefined}>
						<FieldLabel htmlFor={`rename-${tag.id}`}>Name</FieldLabel>
						<Input
							id={`rename-${tag.id}`}
							value={name}
							maxLength={40}
							onChange={(event) => setName(event.target.value)}
							aria-invalid={error ? true : undefined}
						/>
						<FieldError>{error}</FieldError>
					</Field>
					<DialogFooter showCloseButton>
						<Button type="submit">Rename</Button>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	)
}

/** The three ways to delete a tag, from the design: remove only, merge into another, re-tag. */
function DeleteTagDialog({
	tag,
	tags,
	open,
	onOpenChange,
}: {
	tag: TagRow
	tags: TagRow[]
	open: boolean
	onOpenChange: (open: boolean) => void
}) {
	const query_client = useQueryClient()
	const others = tags.filter((other) => other.id !== tag.id)
	const merge_items = others.map((other) => ({ value: other.id, label: other.name }))
	const [choice, setChoice] = useState<Choice>("remove")
	const [into, setInto] = useState<string | null>(others[0]?.id ?? null)
	const [error, setError] = useState<string | null>(null)
	const [pending, setPending] = useState(false)
	const count = tag.itemCount === 1 ? "1 item" : `${tag.itemCount} items`

	async function confirm() {
		setPending(true)
		const result = await deleteTagAction({
			tagId: tag.id,
			choice: choice === "merge" ? { kind: "merge", intoId: into } : { kind: choice },
		})
		setPending(false)
		if ("error" in result) return setError(result.error)
		await query_client.invalidateQueries({ queryKey: ["items"] })
		toast.success(choice === "retag" ? `Deleted; re-tagging ${count}` : "Tag deleted")
		onOpenChange(false)
	}

	return (
		<AlertDialog open={open} onOpenChange={onOpenChange}>
			<AlertDialogContent>
				<AlertDialogHeader>
					<AlertDialogTitle>Delete the tag “{tag.name}”?</AlertDialogTitle>
					<AlertDialogDescription>
						{count} {tag.itemCount === 1 ? "has" : "have"} it. The items themselves are never
						deleted.
					</AlertDialogDescription>
				</AlertDialogHeader>
				<RadioGroup value={choice} onValueChange={(value) => setChoice(value as Choice)}>
					<Field orientation="horizontal">
						<RadioGroupItem value="remove" id={`remove-${tag.id}`} />
						<FieldContent>
							<FieldLabel htmlFor={`remove-${tag.id}`}>Remove the tag only</FieldLabel>
							<FieldDescription>The items keep their other tags.</FieldDescription>
						</FieldContent>
					</Field>
					<Field orientation="horizontal">
						<RadioGroupItem value="merge" id={`merge-${tag.id}`} disabled={others.length === 0} />
						<FieldContent>
							<FieldLabel htmlFor={`merge-${tag.id}`}>Merge into another tag</FieldLabel>
							<FieldDescription>The items get the tag you pick instead.</FieldDescription>
							{choice === "merge" && (
								<Select items={merge_items} value={into} onValueChange={setInto}>
									<SelectTrigger className="w-full" aria-label="Merge into">
										<SelectValue />
									</SelectTrigger>
									<SelectContent>
										{merge_items.map((option) => (
											<SelectItem key={option.value} value={option.value}>
												{option.label}
											</SelectItem>
										))}
									</SelectContent>
								</Select>
							)}
						</FieldContent>
					</Field>
					<Field orientation="horizontal">
						<RadioGroupItem value="retag" id={`retag-${tag.id}`} />
						<FieldContent>
							<FieldLabel htmlFor={`retag-${tag.id}`}>Re-tag the items</FieldLabel>
							<FieldDescription>
								Gemma picks new tags from each item’s folder. Tags you added by hand stay.
							</FieldDescription>
						</FieldContent>
					</Field>
				</RadioGroup>
				{error && <FieldError>{error}</FieldError>}
				<AlertDialogFooter>
					<AlertDialogCancel>Cancel</AlertDialogCancel>
					<Button
						variant="destructive"
						disabled={pending || (choice === "merge" && !into)}
						onClick={confirm}
					>
						{choice === "merge" ? "Merge and delete" : "Delete tag"}
					</Button>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	)
}
