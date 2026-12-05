ALTER TABLE categories DROP CONSTRAINT uq_categories_parent_name;

CREATE UNIQUE INDEX uq_categories_parent_name
    ON categories (parent_id, lower(name)) NULLS NOT DISTINCT;
