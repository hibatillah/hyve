import Link from "next/link"

/** The public Privacy and Terms pages, from the design canvas: a header with both links, one card. */
export function LegalPage({
	title,
	current,
	updated,
	children,
}: {
	title: string
	current: "privacy" | "terms"
	updated: string
	children: React.ReactNode
}) {
	const links = [
		{ href: "/privacy", label: "Privacy", key: "privacy" },
		{ href: "/terms", label: "Terms", key: "terms" },
	] as const
	return (
		<div className="flex min-h-dvh flex-col bg-content">
			<header className="flex h-14 items-center gap-4 border-b bg-surface px-6">
				<Link href="/" className="text-sm font-semibold">
					Hyve
				</Link>
				<nav aria-label="Legal" className="ml-auto flex gap-1 text-sm">
					{links.map((link) => (
						<Link
							key={link.key}
							href={link.href}
							aria-current={current === link.key ? "page" : undefined}
							className="rounded-md px-2.5 py-1 text-muted-foreground hover:text-foreground aria-[current=page]:bg-muted aria-[current=page]:text-foreground"
						>
							{link.label}
						</Link>
					))}
				</nav>
			</header>
			<main className="flex-1 px-6 pt-12 pb-16">
				<article className="mx-auto max-w-180 rounded-xl bg-surface px-12 pt-10 pb-8 ring-1 ring-foreground/6">
					<h1 className="text-[28px]/9 font-semibold tracking-[-0.02em]">{title}</h1>
					<p className="mt-2 text-[13px] text-muted-foreground">Last updated {updated}</p>
					<div className="[&_h2]:mt-7 [&_h2]:mb-2 [&_h2]:text-base [&_h2]:font-semibold [&_p]:mb-3 [&_p]:text-[15px]/[26px]">
						{children}
					</div>
				</article>
			</main>
		</div>
	)
}
