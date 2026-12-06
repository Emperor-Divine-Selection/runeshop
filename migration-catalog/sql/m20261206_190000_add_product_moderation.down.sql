DROP TABLE product_moderation_logs;

ALTER TABLE products DROP COLUMN forced_off_shelf_reason;
ALTER TABLE products DROP COLUMN forced_off_shelf_by;
ALTER TABLE products DROP COLUMN forced_off_shelf_at;
