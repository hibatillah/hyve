import { CardContent } from "@/components/ui/card"

/** A card's empty state: what would appear here, and what puts it there. */
export function CardEmpty({ children }: { children: React.ReactNode }) {
	return (
		<CardContent>
			<p className="rounded-lg bg-muted px-4 py-6 text-center text-sm text-muted-foreground">
				{children}
			</p>
		</CardContent>
	)
}

/** The count beside a card title, in the page's mono numerals. */
export function CardCount({ children }: { children: React.ReactNode }) {
	return (
		<span className="font-mono text-xs font-normal text-muted-foreground tabular-nums">
			{children}
		</span>
	)
}
