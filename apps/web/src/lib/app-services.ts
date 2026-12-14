import "server-only"

import { embedder, embedding_budget, vision_model } from "@/lib/ai"
import { db } from "@/lib/db"
import { createLinkPreviewer } from "@/lib/link-preview"
import type { DescribeServices } from "@/lib/services/describe"
import type { ItemServices } from "@/lib/services/items"
import { storage } from "@/lib/storage"

export const item_services: ItemServices = { db, storage, previewLink: createLinkPreviewer() }

export const describe_services: DescribeServices = {
	db,
	storage,
	vision: vision_model,
	embedder,
	embeddingBudget: embedding_budget,
}
