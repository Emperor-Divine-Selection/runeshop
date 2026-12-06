ALTER TABLE merchants ADD COLUMN must_change_password boolean NOT NULL DEFAULT false;
ALTER TABLE operators ADD COLUMN must_change_password boolean NOT NULL DEFAULT false;
