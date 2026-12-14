CREATE TYPE "public"."describe_status" AS ENUM('waiting', 'running', 'done', 'failed');--> statement-breakpoint
CREATE TYPE "public"."import_status" AS ENUM('running', 'paused', 'done', 'failed');--> statement-breakpoint
CREATE TYPE "public"."job_kind" AS ENUM('describe', 'retag', 'embed');--> statement-breakpoint
CREATE TYPE "public"."job_status" AS ENUM('queued', 'running', 'done', 'failed', 'dead');--> statement-breakpoint
CREATE TYPE "public"."sync_status" AS ENUM('pending', 'done', 'failed');--> statement-breakpoint
CREATE TABLE "ai_usage" (
	"day" date NOT NULL,
	"model" text NOT NULL,
	"requests" integer DEFAULT 0 NOT NULL,
	CONSTRAINT "ai_usage_day_model_pk" PRIMARY KEY("day","model")
);
--> statement-breakpoint
CREATE TABLE "import_mapping" (
	"user_id" text NOT NULL,
	"platform" "platform" NOT NULL,
	"source_collection" text NOT NULL,
	"folder_id" text NOT NULL,
	CONSTRAINT "import_mapping_user_id_platform_source_collection_pk" PRIMARY KEY("user_id","platform","source_collection")
);
--> statement-breakpoint
CREATE TABLE "import_run" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"platform" "platform" NOT NULL,
	"source_collection" text,
	"status" "import_status" DEFAULT 'running' NOT NULL,
	"cursor" jsonb,
	"seen" integer DEFAULT 0 NOT NULL,
	"created" integer DEFAULT 0 NOT NULL,
	"skipped_duplicate" integer DEFAULT 0 NOT NULL,
	"failed" integer DEFAULT 0 NOT NULL,
	"started_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"finished_at" timestamp (3) with time zone
);
--> statement-breakpoint
CREATE TABLE "item_description" (
	"item_id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"summary" text DEFAULT '' NOT NULL,
	"attributes" jsonb DEFAULT '{}'::jsonb NOT NULL,
	"search_text" "tsvector" GENERATED ALWAYS AS (to_tsvector('simple', coalesce(summary, '') || ' ' || coalesce(attributes::text, ''))) STORED,
	"embedding" vector(768),
	"vision_model" text,
	"embed_model" text,
	"prompt_version" integer DEFAULT 1 NOT NULL,
	"folder_id_at_describe" text,
	"edited_by_user" boolean DEFAULT false NOT NULL,
	"generated_at" timestamp (3) with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "vision_job" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"item_id" text NOT NULL,
	"kind" "job_kind" NOT NULL,
	"status" "job_status" DEFAULT 'queued' NOT NULL,
	"attempts" integer DEFAULT 0 NOT NULL,
	"max_attempts" integer DEFAULT 5 NOT NULL,
	"run_after" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"locked_at" timestamp (3) with time zone,
	"last_error" text,
	"model_used" text,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"finished_at" timestamp (3) with time zone
);
--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "describe_status" "describe_status" DEFAULT 'waiting' NOT NULL;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "sync_status" "sync_status" DEFAULT 'done' NOT NULL;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "sync_attempts" integer DEFAULT 0 NOT NULL;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "sync_after" timestamp (3) with time zone;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "sync_priority" integer DEFAULT 0 NOT NULL;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "sync_locked_until" timestamp (3) with time zone;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "last_sync_error" text;--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "import_run_id" text;--> statement-breakpoint
ALTER TABLE "tag" ADD COLUMN "embedding" vector(768);--> statement-breakpoint
ALTER TABLE "import_mapping" ADD CONSTRAINT "import_mapping_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "import_mapping" ADD CONSTRAINT "import_mapping_folder_fk" FOREIGN KEY ("folder_id","user_id") REFERENCES "public"."folder"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "import_run" ADD CONSTRAINT "import_run_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item_description" ADD CONSTRAINT "item_description_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item_description" ADD CONSTRAINT "item_description_item_fk" FOREIGN KEY ("item_id","user_id") REFERENCES "public"."item"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "vision_job" ADD CONSTRAINT "vision_job_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "vision_job" ADD CONSTRAINT "vision_job_item_fk" FOREIGN KEY ("item_id","user_id") REFERENCES "public"."item"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "item_description_user_idx" ON "item_description" USING btree ("user_id");--> statement-breakpoint
CREATE INDEX "item_description_search_idx" ON "item_description" USING gin ("search_text");--> statement-breakpoint
CREATE INDEX "item_description_embedding_idx" ON "item_description" USING hnsw ("embedding" vector_cosine_ops);--> statement-breakpoint
CREATE INDEX "vision_job_queue_idx" ON "vision_job" USING btree ("status","run_after") WHERE status = 'queued';--> statement-breakpoint
CREATE UNIQUE INDEX "vision_job_open_unique" ON "vision_job" USING btree ("item_id","kind") WHERE status in ('queued', 'running');--> statement-breakpoint
CREATE INDEX "vision_job_user_status_idx" ON "vision_job" USING btree ("user_id","status");--> statement-breakpoint
ALTER TABLE "item" ADD CONSTRAINT "item_import_run_fk" FOREIGN KEY ("import_run_id") REFERENCES "public"."import_run"("id") ON DELETE set null ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "item_user_describe_idx" ON "item" USING btree ("user_id","describe_status");--> statement-breakpoint
CREATE INDEX "item_sync_queue_idx" ON "item" USING btree ("user_id","sync_status","sync_priority" DESC NULLS LAST,"sync_after");