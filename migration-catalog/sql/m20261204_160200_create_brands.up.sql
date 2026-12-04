CREATE TYPE brand_status AS ENUM ('active', 'disabled');

CREATE TABLE brands (
    id          uuid PRIMARY KEY,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    name        varchar(64) NOT NULL,
    logo_key    varchar(255),
    sort_order  integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    status      brand_status NOT NULL DEFAULT 'active'
);

CREATE UNIQUE INDEX uq_brands_name ON brands (lower(name));
CREATE INDEX idx_brands_status ON brands (status);

CREATE TRIGGER trg_brands_updated_at
    BEFORE UPDATE ON brands
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
