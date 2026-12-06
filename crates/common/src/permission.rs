//! 路由要用的权限码常量。
//!
//! **运行时权限目录在数据库 `identity_db.permissions`**：
//! 有哪些码、中文名、分组、排序，都以表为准。
//! 这里只保留接口要引用的字符串，避免路由里写裸字符串写错。
//!
//! 新增一个权限 = 改代码（常量 + 路由）+ 加数据库种子；不是纯后台操作。
//! 命名规则：`资源.动作`，小写，点分隔。

/// 商户端权限码。
pub mod merchant {
    pub const PRODUCT_VIEW: &str = "product.view";
    pub const PRODUCT_CREATE: &str = "product.create";
    pub const PRODUCT_EDIT: &str = "product.edit";
    pub const PRODUCT_ATTRIBUTES_MANAGE: &str = "product.attributes.manage";
    pub const PRODUCT_IMAGES_MANAGE: &str = "product.images.manage";
    pub const PRODUCT_SKU_MANAGE: &str = "product.sku.manage";
    pub const PRODUCT_PRICE_EDIT: &str = "product.price.edit";
    pub const PRODUCT_PUBLISH: &str = "product.publish";
    pub const PRODUCT_OFF_SHELF: &str = "product.off_shelf";
    pub const PRODUCT_ARCHIVE: &str = "product.archive";
    pub const PRODUCT_RESTORE: &str = "product.restore";

    pub const CATEGORY_VIEW: &str = "category.view";
    pub const BRAND_VIEW: &str = "brand.view";
    pub const SPEC_VIEW: &str = "spec.view";
    pub const ATTRIBUTE_VIEW: &str = "attribute.view";

    pub const SHOP_PROFILE_VIEW: &str = "shop.profile.view";
    pub const SHOP_PROFILE_EDIT: &str = "shop.profile.edit";
    pub const SHOP_LOGO_MANAGE: &str = "shop.logo.manage";

    pub const STAFF_VIEW: &str = "staff.view";
    pub const STAFF_ACCOUNT_MANAGE: &str = "staff.account.manage";
    pub const STAFF_ROLE_MANAGE: &str = "staff.role.manage";
    pub const AUDIT_VIEW: &str = "audit.view";
}

/// 运营端权限码。
pub mod operator {
    pub const MERCHANT_APPLICATION_LIST: &str = "merchant_application.list";
    pub const MERCHANT_APPLICATION_REVIEW: &str = "merchant_application.review";
    pub const MERCHANT_VIEW: &str = "merchant.view";
    pub const MERCHANT_INVITE_RESEND: &str = "merchant.invite.resend";
    pub const MERCHANT_FREEZE: &str = "merchant.freeze";
    pub const MERCHANT_UNFREEZE: &str = "merchant.unfreeze";

    pub const SHOP_VIEW: &str = "shop.view";
    pub const SHOP_FREEZE: &str = "shop.freeze";
    pub const SHOP_UNFREEZE: &str = "shop.unfreeze";

    pub const CATEGORY_VIEW: &str = "category.view";
    pub const CATEGORY_CREATE: &str = "category.create";
    pub const CATEGORY_EDIT: &str = "category.edit";
    pub const CATEGORY_DELETE: &str = "category.delete";
    pub const CATEGORY_MOVE: &str = "category.move";
    pub const CATEGORY_ENABLE: &str = "category.enable";
    pub const CATEGORY_DISABLE: &str = "category.disable";

    pub const BRAND_VIEW: &str = "brand.view";
    pub const BRAND_CREATE: &str = "brand.create";
    pub const BRAND_EDIT: &str = "brand.edit";
    pub const BRAND_DELETE: &str = "brand.delete";
    pub const BRAND_ENABLE: &str = "brand.enable";
    pub const BRAND_DISABLE: &str = "brand.disable";
    pub const BRAND_LOGO_MANAGE: &str = "brand.logo.manage";

    pub const SPEC_VIEW: &str = "spec.view";
    pub const SPEC_GROUP_CREATE: &str = "spec.group.create";
    pub const SPEC_GROUP_EDIT: &str = "spec.group.edit";
    pub const SPEC_GROUP_DELETE: &str = "spec.group.delete";
    pub const SPEC_VALUE_CREATE: &str = "spec.value.create";
    pub const SPEC_VALUE_EDIT: &str = "spec.value.edit";
    pub const SPEC_VALUE_DELETE: &str = "spec.value.delete";

    pub const ATTRIBUTE_VIEW: &str = "attribute.view";
    pub const ATTRIBUTE_CREATE: &str = "attribute.create";
    pub const ATTRIBUTE_EDIT: &str = "attribute.edit";
    pub const ATTRIBUTE_DELETE: &str = "attribute.delete";
    pub const ATTRIBUTE_OPTION_CREATE: &str = "attribute.option.create";
    pub const ATTRIBUTE_OPTION_EDIT: &str = "attribute.option.edit";
    pub const ATTRIBUTE_OPTION_DELETE: &str = "attribute.option.delete";

    pub const OPERATOR_ACCOUNT_MANAGE: &str = "operator.account.manage";
    pub const OPERATOR_ROLE_MANAGE: &str = "operator.role.manage";
    pub const AUDIT_VIEW: &str = "audit.view";

    pub const PRODUCT_VIEW: &str = "product.view";
    pub const PRODUCT_FORCE_OFF_SHELF: &str = "product.force_off_shelf";
    pub const PRODUCT_ALLOW_PUBLISH: &str = "product.allow_publish";
}
