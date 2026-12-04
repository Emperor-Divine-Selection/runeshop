CREATE TABLE product_images (
    id          uuid PRIMARY KEY,
    product_id  uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    image_key   varchar(255) NOT NULL,
    sort_order  integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    is_cover    boolean NOT NULL DEFAULT false,
    CONSTRAINT uq_product_images_sort UNIQUE (product_id, sort_order)
);

CREATE UNIQUE INDEX uq_product_images_cover
    ON product_images (product_id)
    WHERE is_cover;

CREATE TRIGGER trg_product_images_updated_at
    BEFORE UPDATE ON product_images
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
