CREATE TABLE product_attribute_values (
    product_id   uuid NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    attribute_id uuid NOT NULL REFERENCES attribute_definitions(id) ON DELETE RESTRICT,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    option_id    uuid,
    value_text   text,
    PRIMARY KEY (product_id, attribute_id),
    CONSTRAINT chk_product_attribute_values_one_value CHECK (
        (option_id IS NOT NULL AND value_text IS NULL)
        OR (option_id IS NULL AND value_text IS NOT NULL)
    ),
    CONSTRAINT fk_product_attribute_values_option
        FOREIGN KEY (option_id, attribute_id)
        REFERENCES attribute_options (id, attribute_id)
        ON DELETE RESTRICT
);

CREATE INDEX idx_product_attribute_values_attribute
    ON product_attribute_values (attribute_id);
CREATE INDEX idx_product_attribute_values_option
    ON product_attribute_values (option_id);

CREATE TRIGGER trg_product_attribute_values_updated_at
    BEFORE UPDATE ON product_attribute_values
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
