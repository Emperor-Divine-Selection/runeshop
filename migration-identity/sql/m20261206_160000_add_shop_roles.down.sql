DELETE FROM merchant_role_permissions
WHERE permission IN ('staff.view', 'staff.account.manage', 'staff.role.manage', 'audit.view');
DELETE FROM operator_role_permissions
WHERE permission IN ('operator.account.manage', 'operator.role.manage', 'audit.view');

DELETE FROM permissions
WHERE (scope = 'merchant' AND code IN (
        'staff.view', 'staff.account.manage', 'staff.role.manage', 'audit.view'))
   OR (scope = 'operator' AND code IN (
        'operator.account.manage', 'operator.role.manage', 'audit.view'));

ALTER TABLE permissions DROP COLUMN assignable;

DROP INDEX uq_operator_roles_name;
ALTER TABLE operator_roles ALTER COLUMN code TYPE varchar(32);
ALTER TABLE operator_roles DROP COLUMN is_protected;

DROP INDEX uq_merchant_roles_shop_name;
DROP INDEX uq_merchant_roles_shop_code;
DROP INDEX uq_merchant_roles_builtin_code;

DELETE FROM merchant_roles WHERE shop_id IS NOT NULL;

ALTER TABLE merchant_roles ALTER COLUMN code TYPE varchar(32);
ALTER TABLE merchant_roles DROP COLUMN is_protected;
ALTER TABLE merchant_roles DROP COLUMN shop_id;

CREATE UNIQUE INDEX uq_merchant_roles_code ON merchant_roles (code);

INSERT INTO merchant_roles (id, code, name)
VALUES ('01a203c0-dc25-766a-ac3d-893a73e387b7', 'staff', '店小二')
ON CONFLICT (code) DO NOTHING;
