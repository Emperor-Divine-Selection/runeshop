-- 登录成功审计：append-only，按月分区
-- 分区键是 created_at，所以主键必须包含它（PG 对分区表的唯一约束要求）
CREATE TABLE login_audits (
    id          uuid        NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    role        varchar(16) NOT NULL CHECK (role IN ('customer', 'merchant', 'operator')),
    user_id     uuid        NOT NULL,
    username    varchar(32) NOT NULL,
    ip          varchar(45),
    user_agent  text,
    PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);

CREATE INDEX idx_login_audits_user ON login_audits (user_id, created_at DESC);

-- 初始分区：本月 + 下两个月；后续由 identity 的维护任务按月补建
DO $$
DECLARE
    month_start date := date_trunc('month', now())::date;
    i           int;
    from_date   date;
    to_date     date;
    part_name   text;
BEGIN
    FOR i IN 0..2 LOOP
        from_date := (month_start + (i || ' months')::interval)::date;
        to_date   := (from_date + interval '1 month')::date;
        part_name := 'login_audits_' || to_char(from_date, 'YYYY_MM');
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF login_audits FOR VALUES FROM (%L) TO (%L)',
            part_name, from_date, to_date
        );
    END LOOP;
END $$;
