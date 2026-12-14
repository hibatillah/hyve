"use client"

import type { McpItem } from "@hyve/contracts"
import { FolderIcon, HashIcon, PlusIcon, SparklesIcon } from "lucide-react"
import { useRouter } from "next/navigation"
import { useEffect, useState } from "react"

import {
	Command,
	CommandDialog,
	CommandEmpty,
	CommandGroup,
	CommandInput,
	CommandItem,
	CommandList,
	CommandSeparator,
	CommandShortcut,
} from "@/components/ui/command"

import { folderLabel, type FolderOption } from "./folder-options"

/** Opening the Add link dialog from anywhere (the palette); AddLinkButton listens for it. */
export const open_add_link_event = "hyve:add-link"

/**
 * Cmd+K / Ctrl+K: jump to a tag or folder, find an item by title or tag as you type, or search the
 * descriptions by meaning. Opening it is a keyboard shortcut, so it appears without animation.
 */
export function CommandPalette({
	folders,
	tags,
}: {
	folders: FolderOption[]
	tags: { id: string; name: string; itemCount: number }[]
}) {
	const router = useRouter()
	const [open, setOpen] = useState(false)
	const [query, setQuery] = useState("")
	const [items, setItems] = useState<McpItem[]>([])
	const [by_meaning, setByMeaning] = useState(false)

	useEffect(() => {
		const onKey = (event: KeyboardEvent) => {
			if (event.key.toLowerCase() === "k" && (event.metaKey || event.ctrlKey)) {
				event.preventDefault()
				setOpen((current) => !current)
			}
		}
		window.addEventListener("keydown", onKey)
		return () => window.removeEventListener("keydown", onKey)
	}, [])

	// Title and tag matches while typing; a short pause keeps it to one request per word.
	useEffect(() => {
		const trimmed = query.trim()
		if (trimmed.length < 2) return
		const controller = new AbortController()
		const timer = setTimeout(async () => {
			const search = new URLSearchParams({ q: trimmed, meaning: by_meaning ? "1" : "0" })
			const response = await fetch(`/api/v1/search?${search}`, { signal: controller.signal }).catch(
				() => null,
			)
			if (response?.ok) setItems(((await response.json()) as { items: McpItem[] }).items)
		}, 180)
		return () => {
			clearTimeout(timer)
			controller.abort()
		}
	}, [query, by_meaning])

	const needle = query.trim().toLowerCase()
	// Results of an earlier, longer query are not shown once the query is too short to search.
	const shown_items = needle.length >= 2 ? items : []
	const matching_tags = tags.filter((tag) => tag.name.includes(needle)).slice(0, 5)
	const matching_folders = folders
		.filter((folder) => folderLabel(folder).toLowerCase().includes(needle))
		.slice(0, 5)

	function close() {
		setOpen(false)
		setQuery("")
		setByMeaning(false)
	}

	return (
		<CommandDialog
			open={open}
			onOpenChange={(next) => (next ? setOpen(true) : close())}
			title="Jump to anything"
			description="Find a tag, folder or saved item"
			className="sm:max-w-xl"
		>
			<Command shouldFilter={false}>
				<CommandInput
					placeholder="Search tags, folders and items"
					value={query}
					onValueChange={(value) => {
						setQuery(value)
						setByMeaning(false)
					}}
				/>
				<CommandList>
					<CommandEmpty>Nothing matches yet.</CommandEmpty>
					{matching_tags.length > 0 && (
						<CommandGroup heading="Tags">
							{matching_tags.map((tag) => (
								<CommandItem
									key={tag.id}
									value={`tag-${tag.id}`}
									onSelect={() => {
										router.push(`/?tag=${tag.id}`)
										close()
									}}
								>
									<HashIcon />
									{tag.name}
									<CommandShortcut>{tag.itemCount} items</CommandShortcut>
								</CommandItem>
							))}
						</CommandGroup>
					)}
					{matching_folders.length > 0 && (
						<CommandGroup heading="Folders">
							{matching_folders.map((folder) => (
								<CommandItem
									key={folder.id}
									value={`folder-${folder.id}`}
									onSelect={() => {
										router.push(`/folders/${folder.id}`)
										close()
									}}
								>
									<FolderIcon />
									{folderLabel(folder)}
								</CommandItem>
							))}
						</CommandGroup>
					)}
					{shown_items.length > 0 && (
						<CommandGroup heading={by_meaning ? "Items by meaning" : "Items"}>
							{shown_items.map((item) => (
								<CommandItem
									key={item.id}
									value={`item-${item.id}`}
									onSelect={() => {
										window.open(item.url, "_blank", "noopener,noreferrer")
										close()
									}}
								>
									{item.thumbnailUrl ? (
										// oxlint-disable-next-line nextjs/no-img-element -- a 28 px signed thumbnail, already resized
										<img
											src={item.thumbnailUrl}
											alt=""
											className="h-5.5 w-7 rounded-sm object-cover"
										/>
									) : (
										<span className="h-5.5 w-7 rounded-sm bg-muted" aria-hidden="true" />
									)}
									<span className="truncate">{item.title ?? item.url}</span>
									<CommandShortcut>
										{item.folder?.replaceAll("/", " › ") ?? "Inbox"}
									</CommandShortcut>
								</CommandItem>
							))}
						</CommandGroup>
					)}
					<CommandSeparator />
					<CommandGroup>
						{needle.length >= 2 && !by_meaning && (
							<CommandItem value="search-meaning" onSelect={() => setByMeaning(true)}>
								<SparklesIcon />
								Search descriptions for “{query.trim()}”
								<CommandShortcut>by meaning</CommandShortcut>
							</CommandItem>
						)}
						<CommandItem
							value="add-link"
							onSelect={() => {
								close()
								window.dispatchEvent(new Event(open_add_link_event))
							}}
						>
							<PlusIcon />
							Add link
						</CommandItem>
					</CommandGroup>
				</CommandList>
			</Command>
		</CommandDialog>
	)
}
