"use client"

import type { ReadPost } from "@hyve/contracts"
import { useQueryClient } from "@tanstack/react-query"
import { PlusIcon } from "lucide-react"
import { useRouter } from "next/navigation"
import { useEffect, useState } from "react"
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
import { saveLinkAction } from "@/lib/actions/item.actions"
import {
	imagesToSave,
	readLinkWithExtension,
	saveImagesWithExtension,
} from "@/lib/extension-bridge"

import { CarouselPicker } from "./carousel-picker"
import { open_add_link_event } from "./command-palette"
import { useExtensionId } from "./extension-context"
import { type FolderOption, folderSelectItems, inbox_value, toFolderId } from "./folder-options"

type Step =
	| { kind: "form" }
	| { kind: "reading" }
	| { kind: "picking"; post: ReadPost; picked: number[] }
	| { kind: "saving" }

export function AddLinkDialog({
	folders,
	defaultFolderId,
	trigger,
}: {
	folders: FolderOption[]
	defaultFolderId?: string | null
	trigger: React.ReactElement
}) {
	const query_client = useQueryClient()
	const router = useRouter()
	const extension_id = useExtensionId()
	const [open, setOpen] = useState(false)
	const [url, setUrl] = useState("")
	const [folder_value, setFolderValue] = useState<string>(defaultFolderId ?? inbox_value)
	const [error, setError] = useState<string | null>(null)
	const [step, setStep] = useState<Step>({ kind: "form" })
	const items = folderSelectItems(folders)
	const folder_id = toFolderId(folder_value)
	const busy = step.kind === "reading" || step.kind === "saving"

	// The Cmd+K palette's "Add link" opens this dialog.
	useEffect(() => {
		const onOpen = () => changeOpen(true)
		window.addEventListener(open_add_link_event, onOpen)
		return () => window.removeEventListener(open_add_link_event, onOpen)
	})

	function changeOpen(next: boolean) {
		// A read or save in flight would finish unseen, so the dialog stays open until it does.
		if (!next && busy) return
		setOpen(next)
		if (next) {
			setUrl("")
			setError(null)
			setStep({ kind: "form" })
			setFolderValue(defaultFolderId ?? inbox_value)
		}
	}

	async function finish(message: string, kind: "success" | "info" = "success") {
		await query_client.invalidateQueries({ queryKey: ["items"] })
		router.refresh()
		toast[kind](message)
		setStep({ kind: "form" })
		setOpen(false)
	}

	function fail(message: string) {
		setError(message)
		setStep({ kind: "form" })
	}

	/** Saves the link with no preview; the extension can fill it in later from the details panel. */
	async function saveWithoutPreview(reason: string) {
		const result = await saveLinkAction({
			url: url.trim(),
			folderId: folder_id,
			withoutPreview: true,
		})
		if ("error" in result) return fail(result.error)
		await finish(`Saved without a preview. ${reason}`, "info")
	}

	async function saveImages(post: ReadPost, image_indexes: number[]) {
		setStep({ kind: "saving" })
		const response = await saveImagesWithExtension(extension_id!, {
			post,
			imageIndexes: image_indexes,
			folderId: folder_id,
		})
		if ("error" in response) {
			return fail(
				response.error.code === "signed_out"
					? "The extension is signed out of Hyve. Sign in again, then retry."
					: response.error.message,
			)
		}
		const saved = response.results.filter((result) => result.status !== "already_saved").length
		const already = response.results.length - saved
		if (saved === 0 && already === 0) return fail("None of the images could be saved. Try again.")
		const parts = [
			saved > 0 && (saved === 1 ? "Saved" : `Saved ${saved} images`),
			already > 0 && `${already} already saved`,
			response.failed > 0 && `${response.failed} failed`,
		].filter(Boolean)
		await finish(parts.join(", "), response.failed > 0 || saved === 0 ? "info" : "success")
	}

	async function submit(event: React.FormEvent<HTMLFormElement>) {
		event.preventDefault()
		setError(null)
		setStep({ kind: "saving" })
		const result = await saveLinkAction({ url: url.trim(), folderId: folder_id })
		if ("error" in result) return fail(result.error)
		if (result.data.status === "already_saved") {
			return finish(`Already saved in ${result.data.folderName ?? "Inbox"}`, "info")
		}
		if (result.data.status === "saved") return finish("Saved")

		// A social post: the extension reads it in a background tab, with the browser's own login.
		if (!extension_id) {
			return saveWithoutPreview("Install the Hyve extension to get previews of posts.")
		}
		setStep({ kind: "reading" })
		const post = await readLinkWithExtension(extension_id, url.trim())
		if (!post) return saveWithoutPreview("The extension couldn’t read the post.")
		const indexes = imagesToSave(post, result.data.imageIndex)
		if (indexes) return saveImages(post, indexes)
		setStep({ kind: "picking", post, picked: [1] })
	}

	return (
		<Dialog open={open} onOpenChange={changeOpen}>
			<DialogTrigger render={trigger} />
			<DialogContent className={step.kind === "picking" ? "sm:max-w-2xl" : undefined}>
				{step.kind === "picking" ? (
					<form
						onSubmit={(event) => {
							event.preventDefault()
							void saveImages(step.post, step.picked)
						}}
						className="flex flex-col gap-6"
					>
						<DialogHeader>
							<DialogTitle>Pick images</DialogTitle>
							<DialogDescription>
								This post has {step.post.imageUrls.length} images. Each one you pick becomes its own
								item.
							</DialogDescription>
						</DialogHeader>
						<CarouselPicker
							imageUrls={step.post.imageUrls}
							picked={step.picked}
							onPickedChange={(picked) => setStep({ ...step, picked })}
						/>
						<DialogFooter>
							<Button type="button" variant="outline" onClick={() => setStep({ kind: "form" })}>
								Back
							</Button>
							<Button type="submit" disabled={step.picked.length === 0}>
								{step.picked.length === 1 ? "Save 1 image" : `Save ${step.picked.length} images`}
							</Button>
						</DialogFooter>
					</form>
				) : (
					<form onSubmit={submit} className="flex flex-col gap-6">
						<DialogHeader>
							<DialogTitle>Add link</DialogTitle>
							<DialogDescription>
								Paste a post or page. Hyve keeps a small thumbnail and the link.
							</DialogDescription>
						</DialogHeader>
						<FieldGroup>
							<Field data-invalid={error ? true : undefined}>
								<FieldLabel htmlFor="add-link-url">Link</FieldLabel>
								<Input
									id="add-link-url"
									type="url"
									inputMode="url"
									placeholder="https://"
									required
									autoFocus
									disabled={busy}
									value={url}
									onChange={(event) => setUrl(event.target.value)}
									aria-invalid={error ? true : undefined}
								/>
								<FieldError>{error}</FieldError>
							</Field>
							<Field>
								<FieldLabel>Folder</FieldLabel>
								<Select
									items={items}
									value={folder_value}
									disabled={busy}
									onValueChange={(value) => setFolderValue(value ?? inbox_value)}
								>
									<SelectTrigger className="w-full">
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
								<FieldDescription aria-live="polite">
									{step.kind === "reading"
										? "Reading the post. The extension opens it in a background tab for a few seconds."
										: "You can change the name, folder and tags later."}
								</FieldDescription>
							</Field>
						</FieldGroup>
						<DialogFooter showCloseButton={!busy}>
							<Button type="submit" disabled={busy || url.trim().length === 0}>
								{step.kind === "reading" ? "Reading…" : busy ? "Saving…" : "Save"}
							</Button>
						</DialogFooter>
					</form>
				)}
			</DialogContent>
		</Dialog>
	)
}

export function AddLinkButton(props: { folders: FolderOption[]; defaultFolderId?: string | null }) {
	return (
		<AddLinkDialog
			{...props}
			trigger={
				<Button className="w-full justify-start">
					<PlusIcon />
					Add link
				</Button>
			}
		/>
	)
}
