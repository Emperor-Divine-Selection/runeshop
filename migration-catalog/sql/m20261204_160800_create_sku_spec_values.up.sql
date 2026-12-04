CREATE TABLE sku_spec_values (
    sku_id         uuid NOT NULL REFERENCES product_skus(id) ON DELETE CASCADE,
    spec_group_id  uuid NOT NULL,
    spec_value_id  uuid NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (sku_id, spec_group_id),
    CONSTRAINT fk_sku_spec_values_value
        FOREIGN KEY (spec_value_id, spec_group_id)
        REFERENCES spec_values (id, group_id)
        ON DELETE RESTRICT
);

CREATE INDEX idx_sku_spec_values_value ON sku_spec_values (spec_value_id);

CREATE TRIGGER trg_sku_spec_values_updated_at
    BEFORE UPDATE ON sku_spec_values
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
