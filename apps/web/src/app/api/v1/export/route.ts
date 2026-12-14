import { apiJson, apiUser } from "@/lib/api"
import { item_services } from "@/lib/app-services"
import { exportLibrary } from "@/lib/services/account"

/** Settings › Account › Export: the whole library as one JSON file. */
export async function GET(request: Request) {
	const user = await apiUser(request, { changes: false })
	if ("response" in user) return user.response
	const data = await exportLibrary(item_services, user.userId)
	const response = apiJson(data)
	const day = data.exportedAt.slice(0, 10)
	response.headers.set("content-disposition", `attachment; filename="hyve-export-${day}.json"`)
	response.headers.set("cache-control", "no-store")
	return response
}
