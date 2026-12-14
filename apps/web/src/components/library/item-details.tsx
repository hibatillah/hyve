"use client"

import { normalizeUrl } from "@hyve/contracts"
import { useQueryClient } from "@tanstack/react-query"
import { ExternalLinkIcon, ImageDownIcon, Trash2Icon, XIcon } from "lucide-react"
import Image from "next/image"
import { useRouter } from "next/navigation"
import { useEffect, useState } from "react"
import { toast } from "sonner"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Field, FieldError, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select"
import { Separator } from "@/components/ui/separator"
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet"
import { Textarea } from "@/components/ui/textarea"
import { prioritizeSyncAction } from "@/lib/actions/import.actions"
import {
	addItemTagAction,
	moveItemAction,
	removeItemTagAction,
	updateItemTextAction,
} from "@/lib/actions/item.actions"
import { readLinkWithExtension, saveImagesWithExtension } from "@/lib/extension-bridge"
import type { GalleryItem } from "@/lib/services/items"

import { DeleteItemDialog } from "./delete-item-dialog"
import { RequeueItemButtons } from "./describe-buttons"
import { useExtensionId } from "./extension-context"
import { type FolderOption, folderSelectItems, inbox_value, toFolderId } from "./folder-options"

const date_format = new Intl.DateTimeFormat("en", { dateStyle: "medium" })
// Labels step back so the values the user edits carry the weight.
const field_label = "text-xs font-medium text-muted-foreground"

/** The right-hand panel: preview and link, then name, folder, tags, note, and delete for one item. */
export function ItemDetails({
	item,
	folders,
	siblings,
	onSelectItem,
}: {
	item: GalleryItem
	folders: FolderOption[]
	/** Other items picked from the same post. */
	siblings: GalleryItem[]
	onSelectItem: (item_id: string) => void
}) {
	const query_client = useQueryClient()
	const [error, setError] = useState<string | null>(null)
	const [delete_open, setDeleteOpen] = useState(false)
	// An imported post still waiting for its picture moves to the front of the sync queue.
	const waiting_for_preview = item.thumbnail === null
	useEffect(() => {
		if (waiting_for_preview) void prioritizeSyncAction(item.id)
	}, [item.id, waiting_for_preview])
	const folder_items = folderSelectItems(folders)

	async function run(action: Promise<{ error: string } | { data: unknown }>, success?: string) {
		const result = await action
		if ("error" in result) {
			setError(result.error)
			return false
		}
		setError(null)
		await query_client.invalidateQueries({ queryKey: ["items"] })
		if (success) toast.success(success)
		return true
	}

	return (
		<div className="flex flex-col p-4">
			{/* Preview first: the image, the way back to the post, and where and when it was saved. */}
			<div className="flex flex-col gap-2">
				{item.thumbnail && (
					<Image
						src={item.thumbnail.url}
						alt=""
						width={item.thumbnail.width}
						height={item.thumbnail.height}
						unoptimized
						className="max-h-80 w-full rounded-lg bg-muted object-contain"
					/>
				)}
				<Button
					variant="outline"
					className="w-full"
					render={<a href={item.url} target="_blank" rel="noreferrer noopener" />}
				>
					<ExternalLinkIcon />
					Open original
				</Button>
				<p className="flex items-center justify-between gap-3 text-xs text-muted-foreground">
					<span className="truncate font-mono">{item.host}</span>
					<span className="shrink-0">{date_format.format(new Date(item.createdAt))}</span>
				</p>
				{!item.thumbnail && <LoadPreviewButton item={item} />}
			</div>

			{siblings.length > 0 && (
				<section aria-labelledby="same-post-heading" className="mt-5 flex flex-col gap-2">
					<h3 id="same-post-heading" className={field_label}>
						From the same post
					</h3>
					<ul className="grid grid-cols-4 gap-2">
						{siblings.map((sibling) => (
							<li key={sibling.id}>
								<button
									type="button"
									onClick={() => onSelectItem(sibling.id)}
									aria-label={`Show ${sibling.title ?? sibling.host}`}
									className="block aspect-square w-full overflow-hidden rounded-md bg-muted ring-1 ring-foreground/6 transition-[box-shadow] hover:ring-foreground/20"
								>
									{sibling.thumbnail && (
										<Image
											src={sibling.thumbnail.url}
											alt=""
											width={sibling.thumbnail.width}
											height={sibling.thumbnail.height}
											unoptimized
											className="size-full object-cover"
										/>
									)}
								</button>
							</li>
						))}
					</ul>
				</section>
			)}

			<Separator className="my-5" />

			<div className="flex flex-col gap-5">
				<Field>
					<FieldLabel htmlFor="item-title" className={field_label}>
						Name
					</FieldLabel>
					<Input
						id="item-title"
						defaultValue={item.title ?? ""}
						placeholder={item.host}
						onBlur={(event) => {
							const title = event.target.value
							if (title !== (item.title ?? ""))
								run(updateItemTextAction({ itemId: item.id, title }))
						}}
						onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
					/>
				</Field>

				<Field>
					<FieldLabel className={field_label}>Folder</FieldLabel>
					<Select
						items={folder_items}
						value={item.folderId ?? inbox_value}
						onValueChange={(value) => {
							const folder_id = toFolderId(value)
							if (folder_id === item.folderId) return
							const name = folder_items.find((option) => option.value === value)?.label
							run(moveItemAction({ itemId: item.id, folderId: folder_id }), `Moved to ${name}`)
						}}
					>
						<SelectTrigger className="w-full" aria-label="Move to folder">
							<SelectValue />
						</SelectTrigger>
						<SelectContent>
							{folder_items.map((option) => (
								<SelectItem key={option.value} value={option.value}>
									{option.label}
								</SelectItem>
							))}
						</SelectContent>
					</Select>
				</Field>

				<Field>
					<FieldLabel htmlFor="item-tag" className={field_label}>
						Tags
					</FieldLabel>
					{item.tags.length > 0 && (
						<ul className="flex flex-wrap gap-1.5">
							{item.tags.map((tag) => (
								<li key={tag.id}>
									<Badge variant="secondary" className="gap-1 pr-0.5">
										{tag.name}
										<Button
											variant="ghost"
											size="icon-xs"
											aria-label={`Remove tag ${tag.name}`}
											onClick={() => run(removeItemTagAction({ itemId: item.id, tagId: tag.id }))}
										>
											<XIcon />
										</Button>
									</Badge>
								</li>
							))}
						</ul>
					)}
					<Input
						id="item-tag"
						placeholder="Add a tag and press Enter"
						onKeyDown={async (event) => {
							if (event.key !== "Enter") return
							event.preventDefault()
							const input = event.currentTarget
							const name = input.value.trim()
							if (!name) return
							if (await run(addItemTagAction({ itemId: item.id, name }))) input.value = ""
						}}
					/>
				</Field>

				<Field>
					<FieldLabel htmlFor="item-note" className={field_label}>
						Note
					</FieldLabel>
					<Textarea
						id="item-note"
						rows={3}
						defaultValue={item.note ?? ""}
						placeholder="Why you saved it"
						onBlur={(event) => {
							const note = event.target.value
							if (note !== (item.note ?? "")) run(updateItemTextAction({ itemId: item.id, note }))
						}}
					/>
				</Field>

				{item.excerpt && (
					<Field>
						<FieldLabel className={field_label}>From the page</FieldLabel>
						<p className="text-sm">{item.excerpt}</p>
					</Field>
				)}

				<Field>
					<FieldLabel className={field_label}>Description</FieldLabel>
					{item.summary ? (
						<p className="text-sm">{item.summary}</p>
					) : (
						<p className="text-sm text-muted-foreground">
							{item.describeStatus === "failed"
								? "Describing this item stopped after several tries."
								: item.thumbnail
									? "Waiting to be described."
									: "Described once it has a preview."}
						</p>
					)}
					{item.thumbnail && <RequeueItemButtons itemId={item.id} />}
				</Field>

				{error && <FieldError>{error}</FieldError>}
			</div>

			<Separator className="my-5" />

			<Button
				variant="ghost"
				size="sm"
				className="self-start text-destructive hover:bg-destructive/10 hover:text-destructive"
				onClick={() => setDeleteOpen(true)}
			>
				<Trash2Icon />
				Delete item
			</Button>
			<DeleteItemDialog itemId={item.id} open={delete_open} onOpenChange={setDeleteOpen} />
		</div>
	)
}

export function ItemDetailsSheet({
	open,
	onOpenChange,
	children,
}: {
	open: boolean
	onOpenChange: (open: boolean) => void
	children: React.ReactNode
}) {
	return (
		<Sheet open={open} onOpenChange={onOpenChange}>
			<SheetContent side="right" showCloseButton={false} className="overflow-y-auto">
				<SheetTitle className="sr-only">Item details</SheetTitle>
				{children}
			</SheetContent>
		</Sheet>
	)
}

/** For a social post saved without a preview: the extension reads the post and adds the thumbnail. */
function LoadPreviewButton({ item }: { item: GalleryItem }) {
	const extension_id = useExtensionId()
	const query_client = useQueryClient()
	const router = useRouter()
	const [loading, setLoading] = useState(false)
	let link: ReturnType<typeof normalizeUrl> | null = null
	try {
		link = normalizeUrl(item.url)
	} catch {
		link = null
	}
	if (!link || link.platform === "web") return null
	const image_index = link.image_index

	async function load() {
		if (!extension_id) {
			toast.info("Install the Hyve extension to load previews of posts.")
			return
		}
		setLoading(true)
		const post = await readLinkWithExtension(extension_id, item.url)
		if (!post) {
			setLoading(false)
			toast.error(
				"The extension couldn’t read the post. Open it and save it from the page instead.",
			)
			return
		}
		// A carousel link without an image number takes its first image.
		const response = await saveImagesWithExtension(extension_id, {
			post,
			imageIndexes: [post.postKind === "carousel" ? image_index || 1 : 0],
			folderId: item.folderId,
		})
		setLoading(false)
		if ("error" in response || response.results.length === 0) {
			toast.error("The preview couldn’t be saved. Try again.")
			return
		}
		await query_client.invalidateQueries({ queryKey: ["items"] })
		router.refresh()
		toast.success("Preview added")
	}

	return (
		<Button variant="secondary" className="w-full" disabled={loading} onClick={load}>
			<ImageDownIcon />
			{loading ? "Reading the post…" : "Load preview"}
		</Button>
	)
}
