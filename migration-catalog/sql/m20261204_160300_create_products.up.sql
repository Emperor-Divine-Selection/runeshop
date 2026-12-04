CREATE TYPE product_status AS ENUM ('draft', 'on_sale', 'off_shelf');

CREATE TABLE products (
    id          uuid PRIMARY KEY,
    shop_id     uuid NOT NULL,
    category_id uuid NOT NULL REFERENCES categories(id) ON DELETE RESTRICT,
    brand_id    uuid REFERENCES brands(id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    name        varchar(255) NOT NULL,
    subtitle    varchar(255),
    description text,
    status      product_status NOT NULL DEFAULT 'draft',
    CONSTRAINT chk_products_name_not_blank CHECK (length(btrim(name)) > 0)
);

CREATE INDEX idx_products_shop_name ON products (shop_id, name);
CREATE INDEX idx_products_category ON products (category_id);
CREATE INDEX idx_products_brand ON products (brand_id);
CREATE INDEX idx_products_status ON products (status);

CREATE TRIGGER trg_products_updated_at
    BEFORE UPDATE ON products
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
