import { redirect } from "next/navigation"

// Settings has no overview page; /settings opens the account page.
export default function SettingsPage() {
	redirect("/settings/account")
}
