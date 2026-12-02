-- 展示名：可空；空 = 前端回退显示 username
ALTER TABLE customers ADD COLUMN nickname varchar(32);
ALTER TABLE merchants ADD COLUMN nickname varchar(32);
ALTER TABLE operators ADD COLUMN nickname varchar(32);
