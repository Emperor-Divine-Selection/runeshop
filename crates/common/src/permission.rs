//! 权限码注册表。
//!
//! 数据库里的角色组只存权限码字符串；**哪些码合法、每个码是什么意思**只在这里定义。
//! 以后角色组界面勾选权限时，也从这份清单生成。
//!
//! 命名规则：`资源.动作`，小写，点分隔。
//! 一个权限码对应一个明确的动作，不要用 `manage` 把读写混在一起。

/// 一条权限的元信息；码本身在 [`merchant`] 里定义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionSpec {
    pub code: &'static str,
    pub label: &'static str,
    pub group: &'static str,
}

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
}

/// 商户端权限清单；顺序就是角色组界面里的展示顺序。
pub const MERCHANT_PERMISSIONS: &[PermissionSpec] = &[
    PermissionSpec {
        code: merchant::PRODUCT_VIEW,
        label: "查看商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_CREATE,
        label: "创建商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_EDIT,
        label: "编辑商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_ATTRIBUTES_MANAGE,
        label: "管理商品参数",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_IMAGES_MANAGE,
        label: "管理商品图集",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_SKU_MANAGE,
        label: "管理 SKU 编码 / 状态",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_PRICE_EDIT,
        label: "修改商品价格",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_PUBLISH,
        label: "上架商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_OFF_SHELF,
        label: "下架商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_ARCHIVE,
        label: "归档商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::PRODUCT_RESTORE,
        label: "恢复商品",
        group: "商品",
    },
    PermissionSpec {
        code: merchant::CATEGORY_VIEW,
        label: "查看类目",
        group: "字典",
    },
    PermissionSpec {
        code: merchant::BRAND_VIEW,
        label: "查看品牌",
        group: "字典",
    },
    PermissionSpec {
        code: merchant::SPEC_VIEW,
        label: "查看规格",
        group: "字典",
    },
    PermissionSpec {
        code: merchant::ATTRIBUTE_VIEW,
        label: "查看类目参数",
        group: "字典",
    },
    PermissionSpec {
        code: merchant::SHOP_PROFILE_VIEW,
        label: "查看店铺资料",
        group: "店铺",
    },
    PermissionSpec {
        code: merchant::SHOP_PROFILE_EDIT,
        label: "编辑店铺资料",
        group: "店铺",
    },
    PermissionSpec {
        code: merchant::SHOP_LOGO_MANAGE,
        label: "管理店铺 logo",
        group: "店铺",
    },
];

pub fn find_merchant(code: &str) -> Option<&'static PermissionSpec> {
    MERCHANT_PERMISSIONS.iter().find(|spec| spec.code == code)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn merchant_permission_codes_are_unique() {
        let mut seen = HashSet::new();

        for spec in MERCHANT_PERMISSIONS {
            assert!(seen.insert(spec.code), "重复的权限码：{}", spec.code);
        }
    }

    #[test]
    fn merchant_permission_codes_are_findable() {
        for spec in MERCHANT_PERMISSIONS {
            assert_eq!(
                find_merchant(spec.code).map(|item| item.code),
                Some(spec.code)
            );
        }
    }
}
