"use client"

import { useTheme } from "@ecosy/next-themes"
import { MonitorIcon, MoonIcon, SunIcon, SunMoonIcon } from "lucide-react"

import {
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSub,
	DropdownMenuSubContent,
	DropdownMenuSubTrigger,
} from "@/components/ui/dropdown-menu"

const theme_options = [
	{ value: "light", label: "Light", icon: SunIcon },
	{ value: "dark", label: "Dark", icon: MoonIcon },
	{ value: "system", label: "System", icon: MonitorIcon },
] as const

/** Light / Dark / System picker for the account menu; the choice is kept in localStorage. */
export function ThemeSubmenu() {
	// theme is undefined until the client reads storage, so nothing shows as picked on the server render.
	const { theme, setTheme } = useTheme()
	return (
		<DropdownMenuSub>
			<DropdownMenuSubTrigger>
				<SunMoonIcon />
				Theme
			</DropdownMenuSubTrigger>
			<DropdownMenuSubContent>
				<DropdownMenuRadioGroup value={theme} onValueChange={(value: string) => setTheme(value)}>
					{theme_options.map((option) => (
						<DropdownMenuRadioItem key={option.value} value={option.value} closeOnClick>
							<option.icon />
							{option.label}
						</DropdownMenuRadioItem>
					))}
				</DropdownMenuRadioGroup>
			</DropdownMenuSubContent>
		</DropdownMenuSub>
	)
}
