DROP INDEX uq_categories_parent_name;

ALTER TABLE categories
    ADD CONSTRAINT uq_categories_parent_name
    UNIQUE NULLS NOT DISTINCT (parent_id, name);
