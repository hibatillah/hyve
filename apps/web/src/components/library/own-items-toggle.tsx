"use client"

import { usePathname, useRouter, useSearchParams } from "next/navigation"

import { Label } from "@/components/ui/label"
import { Switch } from "@/components/ui/switch"

/** On a parent folder: show only its own items, without its subfolders'. Kept in the URL (?own=1). */
export function OwnItemsToggle({ checked }: { checked: boolean }) {
	const router = useRouter()
	const pathname = usePathname()
	const search_params = useSearchParams()
	return (
		<div className="flex items-center gap-2">
			<Switch
				id="only-this-folder"
				checked={checked}
				onCheckedChange={(next) => {
					const search = new URLSearchParams(search_params)
					if (next) search.set("own", "1")
					else search.delete("own")
					const query = search.toString()
					router.replace(query ? `${pathname}?${query}` : pathname, { scroll: false })
				}}
			/>
			<Label htmlFor="only-this-folder" className="text-sm font-normal">
				Only this folder
			</Label>
		</div>
	)
}
