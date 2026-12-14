"use client"

import { XIcon } from "lucide-react"
import { useState } from "react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"

/** Edits a list of tag names: Enter or comma adds, the x on a badge removes. */
export function TagListInput({
	id,
	value,
	onChange,
}: {
	id: string
	value: string[]
	onChange: (next: string[]) => void
}) {
	const [draft, setDraft] = useState("")

	function add() {
		const name = draft.trim().toLowerCase().replace(/\s+/g, "-")
		setDraft("")
		if (name && !value.includes(name)) onChange([...value, name])
	}

	return (
		<div className="flex flex-col gap-2">
			{value.length > 0 && (
				<ul className="flex flex-wrap gap-1.5" aria-label="Starting tags">
					{value.map((name) => (
						<li key={name}>
							<Badge variant="secondary" className="gap-1 pr-0.5">
								{name}
								<Button
									type="button"
									variant="ghost"
									size="icon-xs"
									aria-label={`Remove ${name}`}
									onClick={() => onChange(value.filter((other) => other !== name))}
								>
									<XIcon />
								</Button>
							</Badge>
						</li>
					))}
				</ul>
			)}
			<Input
				id={id}
				value={draft}
				placeholder="Type a tag and press Enter"
				onChange={(event) => setDraft(event.target.value)}
				onBlur={add}
				onKeyDown={(event) => {
					if (event.key === "Enter" || event.key === ",") {
						event.preventDefault()
						add()
					}
				}}
			/>
		</div>
	)
}
