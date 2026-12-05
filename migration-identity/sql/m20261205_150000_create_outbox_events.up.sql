CREATE TABLE outbox_events (
    id           bigserial PRIMARY KEY,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    event_id     uuid NOT NULL UNIQUE,
    event_type   varchar(64) NOT NULL,
    aggregate_id uuid NOT NULL,
    payload      jsonb NOT NULL,
    published_at timestamptz
);

CREATE INDEX idx_outbox_events_unpublished
    ON outbox_events (id)
    WHERE published_at IS NULL;

CREATE INDEX idx_outbox_events_aggregate
    ON outbox_events (aggregate_id, id);

CREATE TRIGGER trg_outbox_events_updated_at
    BEFORE UPDATE ON outbox_events
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();
