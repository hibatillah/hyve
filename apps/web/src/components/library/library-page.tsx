import { Suspense, ViewTransition } from "react"

import { SidebarTrigger } from "@/components/ui/sidebar"
import { Skeleton } from "@/components/ui/skeleton"

/** The content column: a page title row, then the page's own content. */
export function LibraryPage({
	title,
	children,
}: {
	title: React.ReactNode
	children: React.ReactNode
}) {
	return (
		// Pages render this (layouts never re-enter), so moving between library pages crossfades the content while the sidebar stays put.
		<ViewTransition enter="page-enter" exit="page-exit" default="none">
			<div className="flex flex-1 flex-col gap-4 px-5 pt-4 pb-10">
				<div className="flex items-center gap-2">
					<SidebarTrigger className="md:hidden" />
					{title}
				</div>
				<Suspense fallback={<GallerySkeleton />}>{children}</Suspense>
			</div>
		</ViewTransition>
	)
}

export function GallerySkeleton() {
	return (
		<div className="flex gap-2" aria-busy="true" aria-label="Loading">
			{Array.from({ length: 4 }, (_, index) => (
				<div key={index} className="flex flex-1 flex-col gap-2">
					<Skeleton className="h-56" />
					<Skeleton className="h-36" />
				</div>
			))}
		</div>
	)
}

export function PageHeading({ children, count }: { children: React.ReactNode; count?: string }) {
	return (
		<div className="flex items-baseline gap-2.5">
			<h1 className="text-xl font-semibold tracking-tight">{children}</h1>
			{count && (
				<span className="font-mono text-xs text-muted-foreground tabular-nums">{count}</span>
			)}
		</div>
	)
}
