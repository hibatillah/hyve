import type { Metadata } from "next"

import "./globals.css"
import { ThemeProvider } from "@ecosy/next-themes"
import { Geist, Geist_Mono } from "next/font/google"
import Script from "next/script"

import { Toaster } from "@/components/ui/sonner"
import { TooltipProvider } from "@/components/ui/tooltip"
import { cn } from "@/lib/utils"

/** react-grab runs in development, and in a production build only when NEXT_PUBLIC_REACT_GRAB is "true" (read at build time). */
const load_react_grab =
	process.env.NODE_ENV !== "production" || process.env.NEXT_PUBLIC_REACT_GRAB === "true"

const geist = Geist({ subsets: ["latin"], variable: "--font-sans" })
const geist_mono = Geist_Mono({ subsets: ["latin"], variable: "--font-mono" })

export const metadata: Metadata = {
	title: { default: "Hyve", template: "%s | Hyve" },
	description: "A personal library of saved posts and links.",
}

export default function RootLayout({ children }: LayoutProps<"/">) {
	return (
		<html
			lang="en"
			className={cn("font-sans", geist.variable, geist_mono.variable)}
			suppressHydrationWarning
		>
			<body>
				<ThemeProvider
					attribute="class"
					defaultTheme="system"
					enableSystem
					disableTransitionOnChange
				>
					<TooltipProvider>{children}</TooltipProvider>
					<Toaster />
				</ThemeProvider>
				{load_react_grab && (
					<Script
						src="//unpkg.com/react-grab/dist/index.global.js"
						crossOrigin="anonymous"
						strategy="beforeInteractive"
					/>
				)}
			</body>
		</html>
	)
}
