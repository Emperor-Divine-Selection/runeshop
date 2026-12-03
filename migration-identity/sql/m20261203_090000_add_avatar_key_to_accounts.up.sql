-- 头像对象在 Garage 里的 key；NULL = 没设置头像
ALTER TABLE customers ADD COLUMN avatar_key varchar(255);
ALTER TABLE merchants ADD COLUMN avatar_key varchar(255);
ALTER TABLE operators ADD COLUMN avatar_key varchar(255);
