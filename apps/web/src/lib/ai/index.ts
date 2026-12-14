import "server-only"

import { env } from "@/lib/env"

import { createGoogleEmbedder, createGoogleVisionModel } from "./google"

/** Gemma for descriptions, or null when GOOGLE_AI_API_KEY is not set (jobs then wait). */
export const vision_model = env.GOOGLE_AI_API_KEY
	? createGoogleVisionModel(env.GOOGLE_AI_API_KEY)
	: null

export const embedder = env.GOOGLE_AI_API_KEY ? createGoogleEmbedder(env.GOOGLE_AI_API_KEY) : null

/** From Bib's AI Studio limits (Dec 13): 1,000 embedding requests a day, 100 kept for searches and tags. */
export const embedding_budget = { dailyLimit: 1000, reserve: 100 }
