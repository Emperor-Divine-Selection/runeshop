CREATE TABLE audit_logs (
    id          uuid PRIMARY KEY,
    scope       permission_scope NOT NULL,
    shop_id     uuid,
    actor_id    uuid NOT NULL,
    action      varchar(64) NOT NULL,
    target_type varchar(32) NOT NULL,
    target_id   uuid,
    detail      jsonb NOT NULL DEFAULT '{}'::jsonb,
    ip          varchar(45),
    user_agent  text,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX idx_audit_logs_actor
    ON audit_logs (scope, actor_id, created_at DESC);

CREATE INDEX idx_audit_logs_target
    ON audit_logs (scope, target_type, target_id, created_at DESC);

CREATE INDEX idx_audit_logs_shop
    ON audit_logs (shop_id, created_at DESC)
    WHERE shop_id IS NOT NULL;
