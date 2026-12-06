CREATE TABLE catalog_audit_logs (
    id          uuid PRIMARY KEY,
    created_at  timestamptz NOT NULL DEFAULT now(),
    actor_id    uuid NOT NULL,
    action      varchar(64) NOT NULL,
    target_type varchar(32) NOT NULL,
    target_id   uuid NOT NULL,
    detail      jsonb NOT NULL DEFAULT '{}'::jsonb,
    ip          varchar(45),
    user_agent  text
);

CREATE INDEX idx_catalog_audit_logs_action
    ON catalog_audit_logs (action, created_at DESC);

CREATE INDEX idx_catalog_audit_logs_target
    ON catalog_audit_logs (target_type, target_id, created_at DESC);
