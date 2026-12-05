CREATE TABLE shop_visibility (
    shop_id    uuid PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    status     varchar(16) NOT NULL CHECK (status IN ('active', 'frozen')),
    event_seq  bigint NOT NULL CHECK (event_seq > 0)
);

CREATE TRIGGER trg_shop_visibility_updated_at
    BEFORE UPDATE ON shop_visibility
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
