ALTER TABLE login_audits
    ALTER COLUMN user_id DROP NOT NULL;

ALTER TABLE login_audits
    ADD COLUMN outcome varchar(16) NOT NULL DEFAULT 'success'
        CHECK (outcome IN ('success', 'failure'));

ALTER TABLE login_audits
    ADD COLUMN failure_reason varchar(32);

CREATE INDEX idx_login_audits_username
    ON login_audits (username, created_at DESC);
