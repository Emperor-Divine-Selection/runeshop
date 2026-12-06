INSERT INTO permissions (scope, code, label, group_name, sort_order, assignable) VALUES
    ('operator', 'product.view',             '查看商品',          '商品', 390, true),
    ('operator', 'product.force_off_shelf',  '强制下架商品',      '商品', 400, true),
    ('operator', 'product.allow_publish',    '解除强制下架',      '商品', 410, true);
