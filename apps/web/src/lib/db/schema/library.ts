import { createId } from "@paralleldrive/cuid2"
import { sql } from "drizzle-orm"
import {
	boolean,
	customType,
	date,
	foreignKey,
	index,
	integer,
	jsonb,
	pgEnum,
	pgTable,
	primaryKey,
	text,
	timestamp,
	unique,
	uniqueIndex,
	vector,
} from "drizzle-orm/pg-core"

import { user } from "./auth"

export const itemKind = pgEnum("item_kind", ["image", "video", "link"])
export const previewStatus = pgEnum("preview_status", ["ready", "missing"])
export const titleSource = pgEnum("title_source", ["auto", "user"])
export const savedVia = pgEnum("saved_via", ["web", "extension", "mcp", "import"])
export const tagSource = pgEnum("tag_source", ["user", "ai", "import"])
export const tagCreator = pgEnum("tag_creator", ["user", "ai"])
export const postKind = pgEnum("post_kind", ["single", "carousel", "video", "page"])
export const platform = pgEnum("platform", ["x", "instagram", "tiktok", "web"])
export const describeStatus = pgEnum("describe_status", ["waiting", "running", "done", "failed"])
export const syncStatus = pgEnum("sync_status", ["pending", "done", "failed"])
export const jobKind = pgEnum("job_kind", ["describe", "retag", "embed"])
export const jobStatus = pgEnum("job_status", ["queued", "running", "done", "failed", "dead"])
export const importStatus = pgEnum("import_status", ["running", "paused", "done", "failed"])

/** Embedding size for gemini-embedding-001 (768 of its 3072, as the plan decides). */
export const embedding_dimensions = 768

const tsvector = customType<{ data: string }>({ dataType: () => "tsvector" })

const id = () =>
	text("id")
		.primaryKey()
		.$defaultFn(() => createId())
const userId = () =>
	text("user_id")
		.notNull()
		.references(() => user.id, { onDelete: "cascade" })
const createdAt = () =>
	timestamp("created_at", { withTimezone: true, precision: 3 }).defaultNow().notNull()
const updatedAt = () =>
	timestamp("updated_at", { withTimezone: true, precision: 3 })
		.defaultNow()
		.$onUpdate(() => new Date())
		.notNull()

export const folder = pgTable(
	"folder",
	{
		id: id(),
		userId: userId(),
		/** The parent folder; null for a top-level folder. Folders are at most two levels deep. */
		parentId: text("parent_id"),
		name: text("name").notNull(),
		description: text("description"),
		/** Order among siblings (same parent, or the top level). */
		position: integer("position").notNull().default(0),
		createdAt: createdAt(),
		updatedAt: updatedAt(),
	},
	(table) => [
		// Unique among siblings: the same name may appear under different parents.
		uniqueIndex("folder_user_parent_name_unique").on(
			table.userId,
			sql`coalesce(${table.parentId}, '')`,
			sql`lower(${table.name})`,
		),
		unique("folder_id_user_unique").on(table.id, table.userId),
		// A parent with subfolders cannot be deleted by accident; the migration adds a depth trigger.
		foreignKey({
			name: "folder_parent_fk",
			columns: [table.parentId, table.userId],
			foreignColumns: [table.id, table.userId],
		}).onDelete("restrict"),
		index("folder_parent_idx").on(table.parentId),
	],
)

/** One social post, read once; a carousel can give several items. */
export const sourcePost = pgTable(
	"source_post",
	{
		id: id(),
		userId: userId(),
		platform: platform("platform").notNull(),
		/** normalizeUrl() of the post, without an image index. */
		canonicalUrl: text("canonical_url").notNull(),
		authorHandle: text("author_handle"),
		authorName: text("author_name"),
		caption: text("caption"),
		hashtags: text("hashtags")
			.array()
			.notNull()
			.default(sql`'{}'::text[]`),
		postKind: postKind("post_kind").notNull(),
		imageCount: integer("image_count").notNull().default(0),
		fetchedAt: timestamp("fetched_at", { withTimezone: true, precision: 3 }).defaultNow().notNull(),
		rawMeta: jsonb("raw_meta"),
		createdAt: createdAt(),
		updatedAt: updatedAt(),
	},
	(table) => [
		unique("source_post_user_url_unique").on(table.userId, table.canonicalUrl),
		unique("source_post_id_user_unique").on(table.id, table.userId),
	],
)

/** One masonry tile, in exactly one folder or in Inbox (folder_id null). */
export const item = pgTable(
	"item",
	{
		id: id(),
		userId: userId(),
		folderId: text("folder_id"),
		sourcePostId: text("source_post_id"),
		url: text("url").notNull(),
		canonicalUrl: text("canonical_url").notNull(),
		imageIndex: integer("image_index").notNull().default(0),
		kind: itemKind("kind").notNull().default("link"),
		title: text("title"),
		titleSource: titleSource("title_source").notNull().default("auto"),
		excerpt: text("excerpt"),
		note: text("note"),
		previewStatus: previewStatus("preview_status").notNull().default("missing"),
		savedVia: savedVia("saved_via").notNull(),
		savedAt: timestamp("saved_at", { withTimezone: true }),
		describeStatus: describeStatus("describe_status").notNull().default("waiting"),
		/** "pending" for imported items still waiting for the extension to fetch a thumbnail. */
		syncStatus: syncStatus("sync_status").notNull().default("done"),
		syncAttempts: integer("sync_attempts").notNull().default(0),
		syncAfter: timestamp("sync_after", { withTimezone: true, precision: 3 }),
		syncPriority: integer("sync_priority").notNull().default(0),
		syncLockedUntil: timestamp("sync_locked_until", { withTimezone: true, precision: 3 }),
		lastSyncError: text("last_sync_error"),
		importRunId: text("import_run_id"),
		createdAt: createdAt(),
		updatedAt: updatedAt(),
	},
	(table) => [
		// The migration narrows ON DELETE to SET NULL ("folder_id"), which Drizzle cannot express.
		foreignKey({
			name: "item_folder_fk",
			columns: [table.folderId, table.userId],
			foreignColumns: [folder.id, folder.userId],
		}),
		foreignKey({
			name: "item_source_post_fk",
			columns: [table.sourcePostId, table.userId],
			foreignColumns: [sourcePost.id, sourcePost.userId],
		}).onDelete("cascade"),
		index("item_source_post_idx").on(table.sourcePostId),
		unique("item_dedupe_unique").on(table.userId, table.canonicalUrl, table.imageIndex),
		unique("item_id_user_unique").on(table.id, table.userId),
		index("item_user_folder_created_idx").on(table.userId, table.folderId, table.createdAt.desc()),
		index("item_user_created_idx").on(table.userId, table.createdAt.desc()),
		index("item_user_describe_idx").on(table.userId, table.describeStatus),
		index("item_sync_queue_idx").on(
			table.userId,
			table.syncStatus,
			table.syncPriority.desc(),
			table.syncAfter,
		),
		foreignKey({
			name: "item_import_run_fk",
			columns: [table.importRunId],
			foreignColumns: [importRun.id],
		}).onDelete("set null"),
	],
)

/** The stored thumbnail, one per item. */
export const itemImage = pgTable("item_image", {
	itemId: text("item_id")
		.primaryKey()
		.references(() => item.id, { onDelete: "cascade" }),
	objectKey: text("object_key").notNull().unique(),
	width: integer("width").notNull(),
	height: integer("height").notNull(),
	bytes: integer("bytes").notNull(),
	dominantColor: text("dominant_color"),
	sourceImageUrl: text("source_image_url"),
	createdAt: createdAt(),
})

/** Tags are shared across folders; names are lowercase. */
export const tag = pgTable(
	"tag",
	{
		id: id(),
		userId: userId(),
		name: text("name").notNull(),
		/** For "is this new tag like an existing one?"; null until embedded. */
		embedding: vector("embedding", { dimensions: embedding_dimensions }),
		createdBy: tagCreator("created_by").notNull().default("user"),
		createdAt: createdAt(),
	},
	(table) => [
		unique("tag_user_name_unique").on(table.userId, table.name),
		unique("tag_id_user_unique").on(table.id, table.userId),
	],
)

export const itemTag = pgTable(
	"item_tag",
	{
		userId: userId(),
		itemId: text("item_id").notNull(),
		tagId: text("tag_id").notNull(),
		source: tagSource("source").notNull().default("user"),
		createdAt: createdAt(),
	},
	(table) => [
		primaryKey({ columns: [table.itemId, table.tagId] }),
		foreignKey({
			name: "item_tag_item_fk",
			columns: [table.itemId, table.userId],
			foreignColumns: [item.id, item.userId],
		}).onDelete("cascade"),
		foreignKey({
			name: "item_tag_tag_fk",
			columns: [table.tagId, table.userId],
			foreignColumns: [tag.id, tag.userId],
		}).onDelete("cascade"),
		index("item_tag_tag_idx").on(table.tagId),
	],
)

/** Starting tags a folder offers to the tagger. */
export const folderTag = pgTable(
	"folder_tag",
	{
		userId: userId(),
		folderId: text("folder_id").notNull(),
		tagId: text("tag_id").notNull(),
	},
	(table) => [
		primaryKey({ columns: [table.folderId, table.tagId] }),
		foreignKey({
			name: "folder_tag_folder_fk",
			columns: [table.folderId, table.userId],
			foreignColumns: [folder.id, folder.userId],
		}).onDelete("cascade"),
		foreignKey({
			name: "folder_tag_tag_fk",
			columns: [table.tagId, table.userId],
			foreignColumns: [tag.id, tag.userId],
		}).onDelete("cascade"),
	],
)

/** One row per distinct extension failure, counted, so a broken site reader shows up once. */
export const extensionError = pgTable(
	"extension_error",
	{
		id: id(),
		userId: userId(),
		host: text("host").notNull(),
		pageUrl: text("page_url").notNull(),
		selector: text("selector").notNull().default(""),
		errorCode: text("error_code").notNull(),
		message: text("message").notNull().default(""),
		extensionVersion: text("extension_version").notNull(),
		userAgent: text("user_agent"),
		count: integer("count").notNull().default(1),
		firstSeen: timestamp("first_seen", { withTimezone: true, precision: 3 }).defaultNow().notNull(),
		lastSeen: timestamp("last_seen", { withTimezone: true, precision: 3 }).defaultNow().notNull(),
		resolvedAt: timestamp("resolved_at", { withTimezone: true, precision: 3 }),
	},
	(table) => [
		unique("extension_error_unique").on(
			table.userId,
			table.host,
			table.selector,
			table.errorCode,
			table.extensionVersion,
		),
		index("extension_error_user_seen_idx").on(table.userId, table.lastSeen.desc()),
	],
)

/** What the vision model wrote about one item, in the context of its folder. */
export const itemDescription = pgTable(
	"item_description",
	{
		itemId: text("item_id").primaryKey(),
		userId: userId(),
		summary: text("summary").notNull().default(""),
		attributes: jsonb("attributes").$type<Record<string, string>>().notNull().default({}),
		searchText: tsvector("search_text").generatedAlwaysAs(
			sql`to_tsvector('simple', coalesce(summary, '') || ' ' || coalesce(attributes::text, ''))`,
		),
		embedding: vector("embedding", { dimensions: embedding_dimensions }),
		visionModel: text("vision_model"),
		embedModel: text("embed_model"),
		promptVersion: integer("prompt_version").notNull().default(1),
		folderIdAtDescribe: text("folder_id_at_describe"),
		editedByUser: boolean("edited_by_user").notNull().default(false),
		generatedAt: timestamp("generated_at", { withTimezone: true, precision: 3 })
			.defaultNow()
			.notNull(),
	},
	(table) => [
		foreignKey({
			name: "item_description_item_fk",
			columns: [table.itemId, table.userId],
			foreignColumns: [item.id, item.userId],
		}).onDelete("cascade"),
		index("item_description_user_idx").on(table.userId),
		index("item_description_search_idx").using("gin", table.searchText),
		index("item_description_embedding_idx").using("hnsw", table.embedding.op("vector_cosine_ops")),
	],
)

/** The describe / retag / embed queue, claimed with FOR UPDATE SKIP LOCKED. */
export const visionJob = pgTable(
	"vision_job",
	{
		id: id(),
		userId: userId(),
		itemId: text("item_id").notNull(),
		kind: jobKind("kind").notNull(),
		status: jobStatus("status").notNull().default("queued"),
		attempts: integer("attempts").notNull().default(0),
		maxAttempts: integer("max_attempts").notNull().default(5),
		runAfter: timestamp("run_after", { withTimezone: true, precision: 3 }).defaultNow().notNull(),
		lockedAt: timestamp("locked_at", { withTimezone: true, precision: 3 }),
		lastError: text("last_error"),
		modelUsed: text("model_used"),
		createdAt: createdAt(),
		finishedAt: timestamp("finished_at", { withTimezone: true, precision: 3 }),
	},
	(table) => [
		foreignKey({
			name: "vision_job_item_fk",
			columns: [table.itemId, table.userId],
			foreignColumns: [item.id, item.userId],
		}).onDelete("cascade"),
		index("vision_job_queue_idx")
			.on(table.status, table.runAfter)
			.where(sql`status = 'queued'`),
		uniqueIndex("vision_job_open_unique")
			.on(table.itemId, table.kind)
			.where(sql`status in ('queued', 'running')`),
		index("vision_job_user_status_idx").on(table.userId, table.status),
	],
)

/** Model requests per Pacific day, so the embedding budget can keep a reserve for searches. */
export const aiUsage = pgTable(
	"ai_usage",
	{
		day: date("day").notNull(),
		model: text("model").notNull(),
		requests: integer("requests").notNull().default(0),
	},
	(table) => [primaryKey({ columns: [table.day, table.model] })],
)

export const importRun = pgTable("import_run", {
	id: id(),
	userId: userId(),
	platform: platform("platform").notNull(),
	sourceCollection: text("source_collection"),
	status: importStatus("status").notNull().default("running"),
	cursor: jsonb("cursor"),
	seen: integer("seen").notNull().default(0),
	created: integer("created").notNull().default(0),
	skippedDuplicate: integer("skipped_duplicate").notNull().default(0),
	failed: integer("failed").notNull().default(0),
	startedAt: timestamp("started_at", { withTimezone: true, precision: 3 }).defaultNow().notNull(),
	finishedAt: timestamp("finished_at", { withTimezone: true, precision: 3 }),
})

/** When Instagram refuses the extension's fetches, the user's sync queue waits until pausedUntil. */
export const syncPause = pgTable("sync_pause", {
	userId: text("user_id")
		.primaryKey()
		.references(() => user.id, { onDelete: "cascade" }),
	pausedUntil: timestamp("paused_until", { withTimezone: true, precision: 3 }).notNull(),
	reason: text("reason"),
	/** Refusals in a row; each one doubles the wait. Reset by the next successful sync. */
	consecutive: integer("consecutive").notNull().default(0),
})

/** An Instagram or TikTok collection and the Hyve folder its posts go to. */
export const importMapping = pgTable(
	"import_mapping",
	{
		userId: userId(),
		platform: platform("platform").notNull(),
		sourceCollection: text("source_collection").notNull(),
		folderId: text("folder_id").notNull(),
	},
	(table) => [
		primaryKey({ columns: [table.userId, table.platform, table.sourceCollection] }),
		foreignKey({
			name: "import_mapping_folder_fk",
			columns: [table.folderId, table.userId],
			foreignColumns: [folder.id, folder.userId],
		}).onDelete("cascade"),
	],
)

export type Folder = typeof folder.$inferSelect
export type Item = typeof item.$inferSelect
export type ItemImage = typeof itemImage.$inferSelect
export type Tag = typeof tag.$inferSelect
export type SourcePost = typeof sourcePost.$inferSelect
export type ExtensionError = typeof extensionError.$inferSelect
export type VisionJob = typeof visionJob.$inferSelect
export type ItemDescription = typeof itemDescription.$inferSelect
