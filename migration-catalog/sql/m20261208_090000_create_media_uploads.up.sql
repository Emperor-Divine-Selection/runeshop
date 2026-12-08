CREATE TABLE media_uploads (
    id          uuid PRIMARY KEY,
    object_key  varchar(255) NOT NULL UNIQUE,
    shop_id     uuid NOT NULL,
    merchant_id uuid NOT NULL,
    size_bytes  bigint NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    consumed_at timestamptz
);

CREATE INDEX idx_media_uploads_shop_day
    ON media_uploads (shop_id, created_at DESC);

CREATE INDEX idx_media_uploads_pending
    ON media_uploads (created_at)
    WHERE consumed_at IS NULL;
