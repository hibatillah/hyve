export const menu_root_id = "hyve"
export const menu_inbox_id = "hyve:inbox"
export const menu_sign_in_id = "hyve:sign-in"
const folder_prefix = "hyve:folder:"
const group_prefix = "hyve:group:"

const contexts: chrome.contextMenus.CreateProperties["contexts"] = [
	"page",
	"image",
	"link",
	"video",
]

export type MenuFolder = { id: string; name: string; parentId?: string | null }

export type MenuState = { signedIn: true; folders: MenuFolder[] } | { signedIn: false }

// & starts an access key in Chrome menus, so it is doubled to show as text.
const menuTitle = (name: string) => name.replaceAll("&", "&&")

/**
 * The right-click menu: "Add to Hyve" › Inbox and each folder, or a sign-in item. A folder with
 * subfolders opens a submenu: the folder itself first, then its subfolders.
 */
export function menuItems(state: MenuState): chrome.contextMenus.CreateProperties[] {
	if (!state.signedIn) {
		return [{ id: menu_sign_in_id, title: "Sign in to Hyve…", contexts }]
	}
	return [
		{ id: menu_root_id, title: "Add to Hyve", contexts },
		{ id: menu_inbox_id, parentId: menu_root_id, title: "Inbox", contexts },
		...(state.folders.length > 0
			? [{ id: "hyve:separator", parentId: menu_root_id, type: "separator" as const, contexts }]
			: []),
		...state.folders
			.filter((folder) => !folder.parentId)
			.flatMap((folder) => folderEntries(folder, state.folders)),
	]
}

/** The folder a menu item stands for: a folder id, null for Inbox, or undefined for other items. */
export function folderOfMenuItem(menu_item_id: string | number): string | null | undefined {
	const id = String(menu_item_id)
	if (id === menu_inbox_id) return null
	return id.startsWith(folder_prefix) ? id.slice(folder_prefix.length) : undefined
}

function folderEntries(
	folder: MenuFolder,
	all: MenuFolder[],
): chrome.contextMenus.CreateProperties[] {
	const children = all.filter((child) => child.parentId === folder.id)
	const own_item = (parent_id: string) => ({
		id: `${folder_prefix}${folder.id}`,
		parentId: parent_id,
		title: menuTitle(folder.name),
		contexts,
	})
	if (children.length === 0) return [own_item(menu_root_id)]
	const group_id = `${group_prefix}${folder.id}`
	return [
		{ id: group_id, parentId: menu_root_id, title: menuTitle(folder.name), contexts },
		own_item(group_id),
		{ id: `${group_id}:separator`, parentId: group_id, type: "separator" as const, contexts },
		...children.map((child) => ({
			id: `${folder_prefix}${child.id}`,
			parentId: group_id,
			title: menuTitle(child.name),
			contexts,
		})),
	]
}
