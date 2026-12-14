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
				<SidebarProvider>
					<Suspense fallback={<Skeleton className="hidden w-64 shrink-0 rounded-none md:block" />}>
						<AppSidebar />
					</Suspense>
					<SidebarInset className="bg-content">{children}</SidebarInset>
				</SidebarProvider>
			</ExtensionIdProvider>
		</QueryProvider>
	)
}
