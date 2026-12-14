import type { Metadata } from "next"

import { DescribeNowButton, RetryJobButton } from "@/components/library/describe-buttons"
import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { Badge } from "@/components/ui/badge"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { getDescriptionSettings } from "@/lib/data/library.data"

export const metadata: Metadata = { title: "Descriptions" }

export default function DescriptionSettingsPage() {
	return (
		<LibraryPage title={<PageHeading>Descriptions</PageHeading>}>
			<DescriptionSettings />
		</LibraryPage>
	)
}

const number_format = new Intl.NumberFormat("en")

async function DescriptionSettings() {
	const { counts, stopped, embeddingsToday, budget, visionModel, embeddingModel } =
		await getDescriptionSettings()
	const stats = [
		{ label: "Waiting for a description", value: counts.waitingItems },
		{ label: "In the queue", value: counts.queued + counts.running },
		{ label: "Done", value: counts.done },
		{ label: "Stopped", value: counts.dead + counts.failed },
	]
	return (
		<div className="flex max-w-3xl flex-col gap-4">
			<p className="-mt-2 text-sm text-muted-foreground">
				Hyve looks at each saved image and writes a title, a short description and tags, in the
				context of its folder. New saves are described right away; the rest wait for the daily run
				or this button.
			</p>
			<Card>
				<CardHeader className="flex flex-row items-start justify-between gap-4">
					<div className="flex flex-col gap-1">
						<CardTitle>Queue</CardTitle>
						<CardDescription>
							{visionModel
								? `Descriptions by ${visionModel}, search by ${embeddingModel}.`
								: "GOOGLE_AI_API_KEY is not set, so nothing is described yet."}
						</CardDescription>
					</div>
					<DescribeNowButton disabled={!visionModel} />
				</CardHeader>
				<CardContent className="flex flex-col gap-4">
					<dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
						{stats.map((stat) => (
							<div key={stat.label} className="flex flex-col gap-0.5 rounded-lg bg-muted p-3">
								<dt className="text-xs text-muted-foreground">{stat.label}</dt>
								<dd className="font-mono text-lg tabular-nums">
									{number_format.format(stat.value)}
								</dd>
							</div>
						))}
					</dl>
					<p className="text-xs text-muted-foreground">
						Search embeddings today: {number_format.format(embeddingsToday)} of{" "}
						{number_format.format(budget.dailyLimit)} requests. Descriptions stop embedding at{" "}
						{number_format.format(budget.dailyLimit - budget.reserve)} and continue after midnight
						Pacific; the rest is kept for searches and new tags.
					</p>
				</CardContent>
			</Card>

			<section aria-labelledby="stopped-jobs" className="flex flex-col gap-2">
				<h2 id="stopped-jobs" className="text-base font-semibold">
					Stopped
				</h2>
				{stopped.length === 0 ? (
					<p className="rounded-lg border border-dashed p-8 text-center text-sm text-muted-foreground">
						Nothing stopped.
					</p>
				) : (
					<ul className="flex flex-col gap-2">
						{stopped.map((job) => (
							<li
								key={job.id}
								className="flex items-start justify-between gap-4 rounded-lg bg-surface p-3 ring-1 ring-foreground/6"
							>
								<div className="flex min-w-0 flex-col gap-1">
									<a
										href={job.url}
										target="_blank"
										rel="noreferrer noopener"
										className="truncate text-sm font-medium hover:underline"
									>
										{job.title ?? job.url}
									</a>
									<p className="text-xs text-muted-foreground">
										<Badge variant="outline" className="mr-2">
											{job.kind}
										</Badge>
										{job.lastError ?? "Stopped"}
									</p>
								</div>
								{job.status === "dead" && <RetryJobButton jobId={job.id} />}
							</li>
						))}
					</ul>
				)}
			</section>
		</div>
	)
}
