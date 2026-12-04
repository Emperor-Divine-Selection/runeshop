CREATE TABLE attribute_options (
    id            uuid PRIMARY KEY,
    attribute_id  uuid NOT NULL REFERENCES attribute_definitions(id) ON DELETE CASCADE,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    value         varchar(64) NOT NULL,
    sort_order    integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    CONSTRAINT uq_attribute_options_id_attribute UNIQUE (id, attribute_id),
    CONSTRAINT chk_attribute_options_value_not_blank CHECK (length(btrim(value)) > 0)
);

CREATE UNIQUE INDEX uq_attribute_options_attribute_value
    ON attribute_options (attribute_id, lower(value));

CREATE INDEX idx_attribute_options_attribute
    ON attribute_options (attribute_id);

CREATE TRIGGER trg_attribute_options_updated_at
    BEFORE UPDATE ON attribute_options
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
