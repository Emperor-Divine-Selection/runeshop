ALTER TABLE merchant_roles ADD COLUMN shop_id uuid REFERENCES shops(id) ON DELETE CASCADE;
ALTER TABLE merchant_roles ADD COLUMN is_protected boolean NOT NULL DEFAULT false;
ALTER TABLE merchant_roles ALTER COLUMN code TYPE varchar(64);

DROP INDEX uq_merchant_roles_code;
CREATE UNIQUE INDEX uq_merchant_roles_builtin_code
    ON merchant_roles (code) WHERE shop_id IS NULL;
CREATE UNIQUE INDEX uq_merchant_roles_shop_code
    ON merchant_roles (shop_id, code) WHERE shop_id IS NOT NULL;
CREATE UNIQUE INDEX uq_merchant_roles_shop_name
    ON merchant_roles (shop_id, lower(name)) WHERE shop_id IS NOT NULL;

UPDATE merchant_roles SET is_protected = true WHERE code = 'owner';

-- 旧的全局 staff 组没有账号在用；删掉，自建组取代它
DELETE FROM merchant_roles
WHERE code = 'staff'
  AND NOT EXISTS (SELECT 1 FROM merchants WHERE merchants.role_id = merchant_roles.id);

ALTER TABLE operator_roles ADD COLUMN is_protected boolean NOT NULL DEFAULT false;
ALTER TABLE operator_roles ALTER COLUMN code TYPE varchar(64);
UPDATE operator_roles SET is_protected = true WHERE code = 'super_admin';

CREATE UNIQUE INDEX uq_operator_roles_name ON operator_roles (lower(name));

ALTER TABLE permissions ADD COLUMN assignable boolean NOT NULL DEFAULT true;

INSERT INTO permissions (scope, code, label, group_name, sort_order, assignable) VALUES
    ('merchant', 'staff.view',             '查看员工',          '员工', 190, true),
    ('merchant', 'staff.account.manage',   '管理员工账号',      '员工', 200, false),
    ('merchant', 'staff.role.manage',      '管理角色组',        '员工', 210, false),
    ('merchant', 'audit.view',             '查看审计日志',      '审计', 220, true),

    ('operator', 'operator.account.manage', '管理运营账号',      '平台', 360, false),
    ('operator', 'operator.role.manage',    '管理运营角色组',    '平台', 370, false),
    ('operator', 'audit.view',              '查看审计日志',      '审计', 380, true);
