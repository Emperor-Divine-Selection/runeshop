ALTER TABLE merchant_applications RENAME COLUMN reviewer_id TO reviewed_by;

ALTER TABLE operator_roles RENAME COLUMN code TO permission;
ALTER INDEX uq_operator_roles_code RENAME TO uq_operator_roles_permission;

ALTER TABLE merchant_roles RENAME COLUMN code TO permission;
ALTER INDEX uq_merchant_roles_code RENAME TO uq_merchant_roles_permission;
