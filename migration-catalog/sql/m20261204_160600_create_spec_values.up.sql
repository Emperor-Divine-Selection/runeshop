CREATE TABLE spec_values (
    id          uuid PRIMARY KEY,
    group_id    uuid NOT NULL REFERENCES spec_groups(id) ON DELETE CASCADE,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    value       varchar(64) NOT NULL,
    sort_order  integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    CONSTRAINT uq_spec_values_id_group UNIQUE (id, group_id),
    CONSTRAINT chk_spec_values_value_not_blank CHECK (length(btrim(value)) > 0)
);

CREATE UNIQUE INDEX uq_spec_values_group_value
    ON spec_values (group_id, lower(value));

CREATE TRIGGER trg_spec_values_updated_at
    BEFORE UPDATE ON spec_values
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
