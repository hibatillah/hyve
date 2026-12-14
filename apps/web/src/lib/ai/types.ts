/** A model that answers a text prompt, optionally about one image (Gemma on the Gemini API). */
export type VisionModel = {
	name: string
	generate(input: {
		prompt: string
		image?: { bytes: Uint8Array; mimeType: string }
	}): Promise<string>
}

export type EmbeddingTask = "document" | "query" | "similarity"

/** Turns texts into unit-length vectors; one call is one request against the daily limit. */
export type Embedder = {
	name: string
	dimensions: number
	/** The most texts one request may carry. */
	batchSize: number
	embed(texts: string[], task: EmbeddingTask): Promise<number[][]>
}

/** The model refused for now (HTTP 429 or a timeout); the job goes back in the queue. */
export class ModelBusyError extends Error {
	constructor(
		message: string,
		readonly retryAfterSeconds: number | null = null,
	) {
		super(message)
		this.name = "ModelBusyError"
	}
}
