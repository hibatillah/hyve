/** Inbox is not a folder row; the pickers use this value for it. */
export const inbox_value = "inbox"

export type FolderOption = {
	id: string
	name: string
	parentId?: string | null
	/** "K-pop/TWICE" for a subfolder. */
	path?: string
	subfolderCount?: number
}

/** "K-pop › TWICE" for a subfolder, the name for a top-level folder. */
export function folderLabel(folder: FolderOption): string {
	return (folder.path ?? folder.name).replaceAll("/", " › ")
}

/** Inbox first, then folders in tree order (the order listFolders returns). */
export function folderSelectItems(folders: FolderOption[]) {
	return [
		{ value: inbox_value, label: "Inbox" },
		...folders.map((folder) => ({ value: folder.id, label: folderLabel(folder) })),
	]
}

export function toFolderId(value: string | null): string | null {
	return !value || value === inbox_value ? null : value
}
