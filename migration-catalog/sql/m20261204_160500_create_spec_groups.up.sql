CREATE TABLE spec_groups (
    id          uuid PRIMARY KEY,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    name        varchar(32) NOT NULL,
    sort_order  integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    CONSTRAINT chk_spec_groups_name_not_blank CHECK (length(btrim(name)) > 0)
);

CREATE UNIQUE INDEX uq_spec_groups_name ON spec_groups (lower(name));

CREATE TRIGGER trg_spec_groups_updated_at
    BEFORE UPDATE ON spec_groups
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
