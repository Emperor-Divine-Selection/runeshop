CREATE INDEX idx_products_public_list
    ON products (category_id, created_at DESC, id DESC)
    WHERE status = 'on_sale' AND archived_at IS NULL;

CREATE INDEX idx_products_merchant_list
    ON products (shop_id, archived_at, updated_at DESC, id DESC);
