-- 权限目录：运行时以这张表为准；common 里只保留路由要用的常量。
CREATE TYPE permission_scope AS ENUM ('merchant', 'operator');

CREATE TABLE permissions (
    scope      permission_scope NOT NULL,
    code       varchar(64) NOT NULL,
    label      varchar(64) NOT NULL,
    group_name varchar(32) NOT NULL,
    sort_order integer NOT NULL DEFAULT 0 CHECK (sort_order >= 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (scope, code)
);

CREATE INDEX idx_permissions_scope_sort ON permissions (scope, sort_order, code);

CREATE TRIGGER trg_permissions_updated_at
    BEFORE UPDATE ON permissions
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

INSERT INTO permissions (scope, code, label, group_name, sort_order) VALUES
    ('merchant', 'product.view',              '查看商品',              '商品', 10),
    ('merchant', 'product.create',            '创建商品',              '商品', 20),
    ('merchant', 'product.edit',              '编辑商品',              '商品', 30),
    ('merchant', 'product.attributes.manage', '管理商品参数',          '商品', 40),
    ('merchant', 'product.images.manage',     '管理商品图集',          '商品', 50),
    ('merchant', 'product.sku.manage',        '管理 SKU 编码 / 状态',  '商品', 60),
    ('merchant', 'product.price.edit',        '修改商品价格',          '商品', 70),
    ('merchant', 'product.publish',           '上架商品',              '商品', 80),
    ('merchant', 'product.off_shelf',         '下架商品',              '商品', 90),
    ('merchant', 'product.archive',           '归档商品',              '商品', 100),
    ('merchant', 'product.restore',           '恢复商品',              '商品', 110),
    ('merchant', 'category.view',             '查看类目',              '字典', 120),
    ('merchant', 'brand.view',                '查看品牌',              '字典', 130),
    ('merchant', 'spec.view',                 '查看规格',              '字典', 140),
    ('merchant', 'attribute.view',            '查看类目参数',          '字典', 150),
    ('merchant', 'shop.profile.view',         '查看店铺资料',          '店铺', 160),
    ('merchant', 'shop.profile.edit',         '编辑店铺资料',          '店铺', 170),
    ('merchant', 'shop.logo.manage',          '管理店铺 logo',         '店铺', 180),

    ('operator', 'merchant_application.list',     '查看入驻申请',          '入驻', 10),
    ('operator', 'merchant_application.review',   '审核入驻申请',          '入驻', 20),
    ('operator', 'merchant.view',                 '查看商户',              '商户', 30),
    ('operator', 'merchant.invite.resend',        '重发商户邀请',          '商户', 40),
    ('operator', 'shop.view',                     '查看店铺',              '店铺', 50),
    ('operator', 'shop.freeze',                   '冻结店铺',              '店铺', 60),
    ('operator', 'shop.unfreeze',                 '解冻店铺',              '店铺', 70),
    ('operator', 'category.view',                 '查看类目',              '类目', 80),
    ('operator', 'category.create',               '创建类目',              '类目', 90),
    ('operator', 'category.edit',                 '编辑类目',              '类目', 100),
    ('operator', 'category.delete',               '删除类目',              '类目', 110),
    ('operator', 'category.move',                 '移动类目',              '类目', 120),
    ('operator', 'category.enable',               '启用类目',              '类目', 130),
    ('operator', 'category.disable',              '停用类目',              '类目', 140),
    ('operator', 'brand.view',                    '查看品牌',              '品牌', 150),
    ('operator', 'brand.create',                  '创建品牌',              '品牌', 160),
    ('operator', 'brand.edit',                    '编辑品牌',              '品牌', 170),
    ('operator', 'brand.delete',                  '删除品牌',              '品牌', 180),
    ('operator', 'brand.enable',                  '启用品牌',              '品牌', 190),
    ('operator', 'brand.disable',                 '停用品牌',              '品牌', 200),
    ('operator', 'brand.logo.manage',             '管理品牌 logo',         '品牌', 210),
    ('operator', 'spec.view',                     '查看规格',              '规格', 220),
    ('operator', 'spec.group.create',             '创建规格组',            '规格', 230),
    ('operator', 'spec.group.edit',               '编辑规格组',            '规格', 240),
    ('operator', 'spec.group.delete',             '删除规格组',            '规格', 250),
    ('operator', 'spec.value.create',             '创建规格值',            '规格', 260),
    ('operator', 'spec.value.edit',               '编辑规格值',            '规格', 270),
    ('operator', 'spec.value.delete',             '删除规格值',            '规格', 280),
    ('operator', 'attribute.view',                '查看类目参数',          '参数', 290),
    ('operator', 'attribute.create',              '创建类目参数',          '参数', 300),
    ('operator', 'attribute.edit',                '编辑类目参数',          '参数', 310),
    ('operator', 'attribute.delete',              '删除类目参数',          '参数', 320),
    ('operator', 'attribute.option.create',       '创建参数选项',          '参数', 330),
    ('operator', 'attribute.option.edit',         '编辑参数选项',          '参数', 340),
    ('operator', 'attribute.option.delete',       '删除参数选项',          '参数', 350);
