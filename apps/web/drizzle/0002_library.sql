CREATE TYPE "public"."item_kind" AS ENUM('image', 'video', 'link');--> statement-breakpoint
CREATE TYPE "public"."preview_status" AS ENUM('ready', 'missing');--> statement-breakpoint
CREATE TYPE "public"."saved_via" AS ENUM('web', 'extension', 'mcp', 'import');--> statement-breakpoint
CREATE TYPE "public"."tag_creator" AS ENUM('user', 'ai');--> statement-breakpoint
CREATE TYPE "public"."tag_source" AS ENUM('user', 'ai', 'import');--> statement-breakpoint
CREATE TYPE "public"."title_source" AS ENUM('auto', 'user');--> statement-breakpoint
CREATE TABLE "folder" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"name" text NOT NULL,
	"description" text,
	"position" integer DEFAULT 0 NOT NULL,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"updated_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "folder_id_user_unique" UNIQUE("id","user_id")
);
--> statement-breakpoint
CREATE TABLE "folder_tag" (
	"user_id" text NOT NULL,
	"folder_id" text NOT NULL,
	"tag_id" text NOT NULL,
	CONSTRAINT "folder_tag_folder_id_tag_id_pk" PRIMARY KEY("folder_id","tag_id")
);
--> statement-breakpoint
CREATE TABLE "item" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"folder_id" text,
	"url" text NOT NULL,
	"canonical_url" text NOT NULL,
	"image_index" integer DEFAULT 0 NOT NULL,
	"kind" "item_kind" DEFAULT 'link' NOT NULL,
	"title" text,
	"title_source" "title_source" DEFAULT 'auto' NOT NULL,
	"excerpt" text,
	"note" text,
	"preview_status" "preview_status" DEFAULT 'missing' NOT NULL,
	"saved_via" "saved_via" NOT NULL,
	"saved_at" timestamp with time zone,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	"updated_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "item_dedupe_unique" UNIQUE("user_id","canonical_url","image_index"),
	CONSTRAINT "item_id_user_unique" UNIQUE("id","user_id")
);
--> statement-breakpoint
CREATE TABLE "item_image" (
	"item_id" text PRIMARY KEY NOT NULL,
	"object_key" text NOT NULL,
	"width" integer NOT NULL,
	"height" integer NOT NULL,
	"bytes" integer NOT NULL,
	"dominant_color" text,
	"source_image_url" text,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "item_image_object_key_unique" UNIQUE("object_key")
);
--> statement-breakpoint
CREATE TABLE "item_tag" (
	"user_id" text NOT NULL,
	"item_id" text NOT NULL,
	"tag_id" text NOT NULL,
	"source" "tag_source" DEFAULT 'user' NOT NULL,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "item_tag_item_id_tag_id_pk" PRIMARY KEY("item_id","tag_id")
);
--> statement-breakpoint
CREATE TABLE "tag" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"name" text NOT NULL,
	"created_by" "tag_creator" DEFAULT 'user' NOT NULL,
	"created_at" timestamp (3) with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "tag_user_name_unique" UNIQUE("user_id","name"),
	CONSTRAINT "tag_id_user_unique" UNIQUE("id","user_id")
);
--> statement-breakpoint
ALTER TABLE "folder" ADD CONSTRAINT "folder_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "folder_tag" ADD CONSTRAINT "folder_tag_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "folder_tag" ADD CONSTRAINT "folder_tag_folder_fk" FOREIGN KEY ("folder_id","user_id") REFERENCES "public"."folder"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "folder_tag" ADD CONSTRAINT "folder_tag_tag_fk" FOREIGN KEY ("tag_id","user_id") REFERENCES "public"."tag"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item" ADD CONSTRAINT "item_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item" ADD CONSTRAINT "item_folder_fk" FOREIGN KEY ("folder_id","user_id") REFERENCES "public"."folder"("id","user_id") ON DELETE SET NULL ("folder_id") ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item_image" ADD CONSTRAINT "item_image_item_id_item_id_fk" FOREIGN KEY ("item_id") REFERENCES "public"."item"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item_tag" ADD CONSTRAINT "item_tag_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item_tag" ADD CONSTRAINT "item_tag_item_fk" FOREIGN KEY ("item_id","user_id") REFERENCES "public"."item"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "item_tag" ADD CONSTRAINT "item_tag_tag_fk" FOREIGN KEY ("tag_id","user_id") REFERENCES "public"."tag"("id","user_id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "tag" ADD CONSTRAINT "tag_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE UNIQUE INDEX "folder_user_name_unique" ON "folder" USING btree ("user_id",lower("name"));--> statement-breakpoint
CREATE INDEX "item_user_folder_created_idx" ON "item" USING btree ("user_id","folder_id","created_at" DESC NULLS LAST);--> statement-breakpoint
CREATE INDEX "item_user_created_idx" ON "item" USING btree ("user_id","created_at" DESC NULLS LAST);--> statement-breakpoint
CREATE INDEX "item_tag_tag_idx" ON "item_tag" USING btree ("tag_id");