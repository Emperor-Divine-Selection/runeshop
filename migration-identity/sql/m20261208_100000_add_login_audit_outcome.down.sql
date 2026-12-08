DROP INDEX IF EXISTS idx_login_audits_username;

ALTER TABLE login_audits
    DROP COLUMN IF EXISTS failure_reason;

ALTER TABLE login_audits
    DROP COLUMN IF EXISTS outcome;

-- 开发库回滚：失败记录可能没有 user_id，先清掉再恢复 NOT NULL
DELETE FROM login_audits WHERE user_id IS NULL;
ALTER TABLE login_audits
    ALTER COLUMN user_id SET NOT NULL;
