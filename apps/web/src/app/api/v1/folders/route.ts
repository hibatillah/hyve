import { apiJson, apiUser } from "@/lib/api"
import { db } from "@/lib/db"
import { listFolders } from "@/lib/services/folders"

/** Folders for the extension's right-click menu, parents first, with their paths. */
export async function GET(request: Request) {
	const user = await apiUser(request, { changes: false })
	if ("response" in user) return user.response
	const folders = await listFolders(db, user.userId)
	return apiJson({
		folders: folders.map(({ id, name, parentId, path }) => ({ id, name, parentId, path })),
	})
}
