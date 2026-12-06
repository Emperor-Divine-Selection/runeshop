ALTER TABLE products ADD COLUMN forced_off_shelf_at timestamptz;
ALTER TABLE products ADD COLUMN forced_off_shelf_by uuid;
ALTER TABLE products ADD COLUMN forced_off_shelf_reason text;

CREATE TABLE product_moderation_logs (
    id          uuid PRIMARY KEY,
    product_id  uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    shop_id     uuid NOT NULL,
    operator_id uuid NOT NULL,
    action      varchar(32) NOT NULL,
    reason      text,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_product_moderation_logs_product
    ON product_moderation_logs (product_id, created_at DESC);

CREATE INDEX idx_product_moderation_logs_shop
    ON product_moderation_logs (shop_id, created_at DESC);
