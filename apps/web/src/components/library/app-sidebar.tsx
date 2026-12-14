import { getSidebarData } from "@/lib/data/library.data"
import { getSessionUser } from "@/lib/session"

import { SidebarNav } from "./sidebar-nav"

export async function AppSidebar() {
	const [data, user] = await Promise.all([getSidebarData(), getSessionUser()])
	return (
		<SidebarNav
			{...data}
			user={{ name: user?.name || user?.email || "You", email: user?.email ?? "" }}
		/>
	)
}
