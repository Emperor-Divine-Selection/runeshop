CREATE TYPE sku_status AS ENUM ('on_sale', 'off_shelf');

CREATE TABLE product_skus (
    id                    uuid PRIMARY KEY,
    product_id            uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    created_at            timestamptz NOT NULL DEFAULT now(),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    sku_code              varchar(64),
    spec_signature        varchar(255) NOT NULL DEFAULT '',
    price_cents           integer NOT NULL CHECK (price_cents >= 0),
    original_price_cents  integer CHECK (
        original_price_cents IS NULL OR original_price_cents >= price_cents
    ),
    status                sku_status NOT NULL DEFAULT 'on_sale',
    CONSTRAINT uq_product_skus_signature UNIQUE (product_id, spec_signature),
    CONSTRAINT chk_product_skus_code_not_blank CHECK (
        sku_code IS NULL OR length(btrim(sku_code)) > 0
    )
);

CREATE UNIQUE INDEX uq_product_skus_code
    ON product_skus (product_id, sku_code)
    WHERE sku_code IS NOT NULL;

CREATE TRIGGER trg_product_skus_updated_at
    BEFORE UPDATE ON product_skus
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
