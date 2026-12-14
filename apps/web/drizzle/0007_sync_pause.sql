CREATE TABLE "sync_pause" (
	"user_id" text PRIMARY KEY NOT NULL,
	"paused_until" timestamp (3) with time zone NOT NULL,
	"reason" text,
	"consecutive" integer DEFAULT 0 NOT NULL
);
--> statement-breakpoint
ALTER TABLE "sync_pause" ADD CONSTRAINT "sync_pause_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;