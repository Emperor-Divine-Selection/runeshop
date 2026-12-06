ALTER TABLE merchant_roles RENAME COLUMN permission TO code;
ALTER INDEX uq_merchant_roles_permission RENAME TO uq_merchant_roles_code;

ALTER TABLE operator_roles RENAME COLUMN permission TO code;
ALTER INDEX uq_operator_roles_permission RENAME TO uq_operator_roles_code;

ALTER TABLE merchant_applications RENAME COLUMN reviewed_by TO reviewer_id;
