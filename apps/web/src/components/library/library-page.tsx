import { Suspense, ViewTransition } from "react"

import { SidebarTrigger } from "@/components/ui/sidebar"
import { cn } from "@/lib/utils"

import { MasonrySkeleton } from "./masonry-skeleton"

/**
 * The content column: a compact bar with the page's buttons, then the page's own content. The
 * sidebar already says where you are, so the page name is only an h1 for screen readers.
 */
export function LibraryPage({
	title,
	actions,
	fallback = <GallerySkeleton />,
	children,
}: {
	/** The page's name, read by screen readers; null when the content renders its own h1. */
	title: string | null
	actions?: React.ReactNode
	/** Shown while the content loads; defaults to the gallery's columns. */
	fallback?: React.ReactNode
	children: React.ReactNode
}) {
	return (
		// Pages render this (layouts never re-enter), so moving between library pages crossfades the content while the sidebar stays put.
		<ViewTransition enter="page-enter" exit="page-exit" default="none">
			<div className="flex flex-1 flex-col gap-3 p-3">
				{title && <h1 className="sr-only">{title}</h1>}
				{/* Without buttons the bar only holds the phone's sidebar trigger. */}
				<div className={cn("flex items-center gap-2", !actions && "md:hidden")}>
					<SidebarTrigger className="md:hidden" />
					{actions && <div className="ml-auto flex items-center gap-2">{actions}</div>}
				</div>
				<Suspense fallback={fallback}>{children}</Suspense>
			</div>
		</ViewTransition>
	)
}

export function GallerySkeleton() {
	return <MasonrySkeleton />
}
