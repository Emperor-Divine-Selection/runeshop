-- 商品主表：规格 / 价格后续拆表，这里只存商品本身
CREATE TYPE product_status AS ENUM ('on_sale', 'off_shelf');

CREATE TABLE products (
    id              uuid         PRIMARY KEY,
    shop_id         uuid         NOT NULL,
    created_at      timestamptz  NOT NULL DEFAULT now(),
    updated_at      timestamptz  NOT NULL DEFAULT now(),
    name            varchar(255) NOT NULL,
    description     text,
    cover_image_key varchar(255),
    status          product_status NOT NULL DEFAULT 'off_shelf',
    CONSTRAINT uq_products_shop_id_name UNIQUE (shop_id, name)
);

CREATE INDEX idx_products_shop_id ON products (shop_id);
