import { DescribeNowButton, RetryJobButton } from "@/components/library/describe-buttons"
import { Badge } from "@/components/ui/badge"
import {
	Card,
	CardAction,
	CardContent,
	CardDescription,
	CardHeader,
	CardTitle,
} from "@/components/ui/card"
import { getDescriptionSettings } from "@/lib/data/library.data"

import { CardCount, CardEmpty } from "./parts"

const number_format = new Intl.NumberFormat("en")

export async function DescriptionSettings() {
	const { counts, stopped, embeddingsToday, budget, visionModel, embeddingModel } =
		await getDescriptionSettings()
	const stats = [
		{ label: "Waiting for a description", value: counts.waitingItems },
		{ label: "In the queue", value: counts.queued + counts.running },
		{ label: "Done", value: counts.done },
		{ label: "Stopped", value: counts.dead + counts.failed },
	]
	return (
		<div className="flex flex-col gap-4">
			<Card>
				<CardHeader>
					<CardTitle>Description queue</CardTitle>
					<CardDescription>
						{visionModel
							? `Descriptions by ${visionModel}, search by ${embeddingModel}.`
							: "GOOGLE_AI_API_KEY is not set, so nothing is described yet."}
					</CardDescription>
					<CardAction>
						<DescribeNowButton disabled={!visionModel} />
					</CardAction>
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
					<p className="border-t pt-4 text-xs text-muted-foreground">
						Search embeddings today: {number_format.format(embeddingsToday)} of{" "}
						{number_format.format(budget.dailyLimit)} requests. Descriptions stop embedding at{" "}
						{number_format.format(budget.dailyLimit - budget.reserve)} and continue after midnight
						Pacific; the rest is kept for searches and new tags.
					</p>
				</CardContent>
			</Card>

			<Card>
				<CardHeader>
					<CardTitle className="flex items-baseline gap-2">
						Stopped jobs
						<CardCount>{stopped.length}</CardCount>
					</CardTitle>
					<CardDescription>Jobs that kept failing wait here until you retry them.</CardDescription>
				</CardHeader>
				{stopped.length === 0 ? (
					<CardEmpty>
						Nothing stopped. Every saved item is described or still in the queue.
					</CardEmpty>
				) : (
					<CardContent>
						<ul className="flex flex-col divide-y">
							{stopped.map((job) => (
								<li
									key={job.id}
									className="flex items-start justify-between gap-4 py-3 first:pt-0 last:pb-0"
								>
									<div className="flex min-w-0 flex-col gap-1">
										<a
											href={job.url}
											target="_blank"
											rel="noreferrer noopener"
											className="truncate font-medium underline-offset-4 hover:underline"
										>
											{job.title ?? job.url}
										</a>
										<p className="flex items-center gap-2 text-xs text-muted-foreground">
											<Badge variant="outline">{job.kind}</Badge>
											<span className="min-w-0 truncate">{job.lastError ?? "Stopped"}</span>
										</p>
									</div>
									{job.status === "dead" && <RetryJobButton jobId={job.id} />}
								</li>
							))}
						</ul>
					</CardContent>
				)}
			</Card>
		</div>
	)
}
