CREATE TYPE "public"."platform" AS ENUM('x', 'instagram', 'tiktok', 'web');--> statement-breakpoint
CREATE TYPE "public"."post_kind" AS ENUM('single', 'carousel', 'video', 'page');--> statement-breakpoint
CREATE TABLE "extension_error" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"host" text NOT NULL,
	"page_url" text NOT NULL,
	"selector" text DEFAULT '' NOT NULL,
	"error_code" text NOT NULL,
	"message" text DEFAULT '' NOT NULL,
	"extension_version" text NOT NULL,
	"user_agent" text,
	"count" integer DEFAULT 1 NOT NULL,
	"first_seen" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"last_seen" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"resolved_at" timestamp (3) with time zone,
	CONSTRAINT "extension_error_unique" UNIQUE("user_id","host","selector","error_code","extension_version")
);
--> statement-breakpoint
CREATE TABLE "source_post" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"platform" "platform" NOT NULL,
	"canonical_url" text NOT NULL,
	"author_handle" text,
	"author_name" text,
	"caption" text,
	"hashtags" text[] DEFAULT '{}'::text[] NOT NULL,
	"post_kind" "post_kind" NOT NULL,
	"image_count" integer DEFAULT 0 NOT NULL,
	"fetched_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"raw_meta" jsonb,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"updated_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "source_post_user_url_unique" UNIQUE("user_id","canonical_url"),
	CONSTRAINT "source_post_id_user_unique" UNIQUE("id","user_id")
);
--> statement-breakpoint
ALTER TABLE "item" ADD COLUMN "source_post_id" text;--> statement-breakpoint
ALTER TABLE "extension_error" ADD CONSTRAINT "extension_error_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "source_post" ADD CONSTRAINT "source_post_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "extension_error_user_seen_idx" ON "extension_error" USING btree ("user_id","last_seen" DESC NULLS LAST);--> statement-breakpoint
ALTER TABLE "item" ADD CONSTRAINT "item_source_post_fk" FOREIGN KEY ("source_post_id","user_id") REFERENCES "public"."source_post"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "item_source_post_idx" ON "item" USING btree ("source_post_id");