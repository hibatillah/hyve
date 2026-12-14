import { type Embedder, type EmbeddingTask, ModelBusyError, type VisionModel } from "./types"

const api_base = "https://generativelanguage.googleapis.com/v1beta/models"
const request_timeout_ms = 90_000

export const default_vision_model = "gemma-4-31b-it"
export const default_embedding_model = "gemini-embedding-001"

const task_types: Record<EmbeddingTask, string> = {
	document: "RETRIEVAL_DOCUMENT",
	query: "RETRIEVAL_QUERY",
	similarity: "SEMANTIC_SIMILARITY",
}

async function post(path: string, api_key: string, body: unknown): Promise<unknown> {
	let response: Response
	try {
		response = await fetch(`${api_base}/${path}`, {
			method: "POST",
			headers: { "content-type": "application/json", "x-goog-api-key": api_key },
			body: JSON.stringify(body),
			signal: AbortSignal.timeout(request_timeout_ms),
		})
	} catch (error) {
		if (error instanceof DOMException && error.name === "TimeoutError") {
			throw new ModelBusyError("The model timed out")
		}
		throw error
	}
	if (response.status === 429 || response.status === 503) {
		const retry_after = Number(response.headers.get("retry-after"))
		throw new ModelBusyError(
			`The model answered ${response.status}`,
			Number.isFinite(retry_after) && retry_after > 0 ? retry_after : null,
		)
	}
	if (!response.ok) {
		const detail = await response.text().catch(() => "")
		throw new Error(`Gemini API ${response.status}: ${detail.slice(0, 300)}`)
	}
	return response.json()
}

/** Gemma through generateContent; the image travels inline as base64. */
export function createGoogleVisionModel(
	api_key: string,
	model = default_vision_model,
): VisionModel {
	return {
		name: model,
		async generate({ prompt, image }) {
			const parts: unknown[] = []
			if (image) {
				parts.push({
					inline_data: {
						mime_type: image.mimeType,
						data: Buffer.from(image.bytes).toString("base64"),
					},
				})
			}
			parts.push({ text: prompt })
			const body = (await post(`${model}:generateContent`, api_key, {
				contents: [{ role: "user", parts }],
				generationConfig: { temperature: 0.2, maxOutputTokens: 1024 },
			})) as { candidates?: { content?: { parts?: { text?: string }[] } }[] }
			const text = body.candidates?.[0]?.content?.parts
				?.map((part) => part.text ?? "")
				.join("")
				.trim()
			if (!text) throw new Error("The model returned no text")
			return text
		},
	}
}

/** Scales a vector to unit length; gemini-embedding-001 only normalizes its full 3072 size. */
export function normalizeVector(values: number[]): number[] {
	const length = Math.sqrt(values.reduce((sum, value) => sum + value * value, 0))
	return length === 0 ? values : values.map((value) => value / length)
}

/** gemini-embedding-001 at 768 dimensions, many texts per batchEmbedContents request. */
export function createGoogleEmbedder(
	api_key: string,
	model = default_embedding_model,
	dimensions = 768,
): Embedder {
	return {
		name: model,
		dimensions,
		batchSize: 100,
		async embed(texts, task) {
			if (texts.length === 0) return []
			const body = (await post(`${model}:batchEmbedContents`, api_key, {
				requests: texts.map((text) => ({
					model: `models/${model}`,
					content: { parts: [{ text: text.slice(0, 8000) }] },
					taskType: task_types[task],
					outputDimensionality: dimensions,
				})),
			})) as { embeddings?: { values?: number[] }[] }
			const vectors = body.embeddings?.map((embedding) => normalizeVector(embedding.values ?? []))
			if (!vectors || vectors.length !== texts.length) {
				throw new Error("The embedding API returned the wrong number of vectors")
			}
			return vectors
		},
	}
}
