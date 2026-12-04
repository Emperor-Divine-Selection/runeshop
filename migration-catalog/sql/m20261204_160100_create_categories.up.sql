CREATE TYPE category_status AS ENUM ('active', 'disabled');

CREATE TABLE categories (
    id          uuid PRIMARY KEY,
    parent_id   uuid REFERENCES categories(id) ON DELETE RESTRICT,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    name        varchar(64) NOT NULL,
    sort_order  integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    status      category_status NOT NULL DEFAULT 'active',
    CONSTRAINT uq_categories_parent_name
        UNIQUE NULLS NOT DISTINCT (parent_id, name)
);

CREATE INDEX idx_categories_parent ON categories (parent_id);
CREATE INDEX idx_categories_status ON categories (status);

CREATE TRIGGER trg_categories_updated_at
    BEFORE UPDATE ON categories
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
