DROP INDEX "folder_user_name_unique";--> statement-breakpoint
ALTER TABLE "folder" ADD COLUMN "parent_id" text;--> statement-breakpoint
ALTER TABLE "folder" ADD CONSTRAINT "folder_parent_fk" FOREIGN KEY ("parent_id","user_id") REFERENCES "public"."folder"("id","user_id") ON DELETE restrict ON UPDATE no action;--> statement-breakpoint
CREATE UNIQUE INDEX "folder_user_parent_name_unique" ON "folder" USING btree ("user_id",coalesce("parent_id", ''),lower("name"));--> statement-breakpoint
CREATE INDEX "folder_parent_idx" ON "folder" USING btree ("parent_id");--> statement-breakpoint
-- Folders are at most two levels deep: a parent must be top-level, and a folder with subfolders cannot get a parent.
CREATE FUNCTION "folder_depth_check"() RETURNS trigger AS $$
BEGIN
	IF NEW.parent_id IS NULL THEN
		RETURN NEW;
	END IF;
	IF NEW.parent_id = NEW.id THEN
		RAISE EXCEPTION 'A folder cannot be its own parent' USING ERRCODE = 'check_violation', CONSTRAINT = 'folder_depth_check';
	END IF;
	IF EXISTS (SELECT 1 FROM "folder" WHERE "id" = NEW.parent_id AND "parent_id" IS NOT NULL) THEN
		RAISE EXCEPTION 'A subfolder cannot have subfolders' USING ERRCODE = 'check_violation', CONSTRAINT = 'folder_depth_check';
	END IF;
	IF EXISTS (SELECT 1 FROM "folder" WHERE "parent_id" = NEW.id) THEN
		RAISE EXCEPTION 'A folder with subfolders cannot become a subfolder' USING ERRCODE = 'check_violation', CONSTRAINT = 'folder_depth_check';
	END IF;
	RETURN NEW;
END;
$$ LANGUAGE plpgsql;--> statement-breakpoint
CREATE TRIGGER "folder_depth_check" BEFORE INSERT OR UPDATE OF "parent_id" ON "folder"
	FOR EACH ROW EXECUTE FUNCTION "folder_depth_check"();
