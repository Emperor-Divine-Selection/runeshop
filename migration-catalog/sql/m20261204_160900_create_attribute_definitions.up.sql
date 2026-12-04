CREATE TYPE attribute_input_type AS ENUM ('text', 'number', 'select');

CREATE TABLE attribute_definitions (
    id           uuid PRIMARY KEY,
    category_id  uuid NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    name         varchar(64) NOT NULL,
    input_type   attribute_input_type NOT NULL,
    is_required  boolean NOT NULL DEFAULT false,
    sort_order   integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    CONSTRAINT chk_attribute_definitions_name_not_blank CHECK (length(btrim(name)) > 0)
);

CREATE UNIQUE INDEX uq_attribute_definitions_category_name
    ON attribute_definitions (category_id, lower(name));

CREATE INDEX idx_attribute_definitions_category
    ON attribute_definitions (category_id);

CREATE TRIGGER trg_attribute_definitions_updated_at
    BEFORE UPDATE ON attribute_definitions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
