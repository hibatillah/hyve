import { Suspense } from "react"

import { AppSidebar } from "@/components/library/app-sidebar"
import { ExtensionIdProvider } from "@/components/library/extension-context"
import { QueryProvider } from "@/components/library/query-provider"
import { RefreshOnFocus } from "@/components/library/refresh-on-focus"
import { SidebarInset, SidebarProvider } from "@/components/ui/sidebar"
import { Skeleton } from "@/components/ui/skeleton"
import { env } from "@/lib/env"

export default function LibraryLayout({ children }: LayoutProps<"/">) {
	return (
		<QueryProvider>
			<ExtensionIdProvider extensionId={env.EXTENSION_ID ?? null}>
				<RefreshOnFocus />
				<SidebarProvider className="bg-content">
					<Suspense fallback={<SidebarSkeleton />}>
						<AppSidebar />
					</Suspense>
					<SidebarInset className="bg-transparent">{children}</SidebarInset>
				</SidebarProvider>
			</ExtensionIdProvider>
		</QueryProvider>
	)
}

// Matches the sidebar: same width, full height.
function SidebarSkeleton() {
	return (
		<div className="sticky top-0 hidden h-svh w-(--sidebar-width) shrink-0 border-r md:block">
			<Skeleton className="size-full rounded-none" />
		</div>
	)
}
