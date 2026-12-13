import { SignInForm } from "./sign-in-form"

export const metadata = { title: "Sign in" }

export default function SignInPage() {
	return (
		<main className="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-6 p-6">
			<h1 className="text-2xl font-semibold">Sign in to Hyve</h1>
			<SignInForm />
		</main>
	)
}
