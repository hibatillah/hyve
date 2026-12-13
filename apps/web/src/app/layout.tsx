import type { Metadata } from "next"

import "./globals.css"

export const metadata: Metadata = {
	title: { default: "Hyve", template: "%s | Hyve" },
	description: "A personal library of saved posts and links.",
}

export default function RootLayout({ children }: LayoutProps<"/">) {
	return (
		<html lang="en">
			<body>{children}</body>
		</html>
	)
}
