use serde::Serialize;

use crate::grpc::PermissionItem;

#[derive(Serialize)]
pub struct PermissionReply {
    pub code: String,
    pub label: String,
    pub group_name: String,
    pub sort_order: i32,
    pub assignable: bool,
}

#[derive(Serialize)]
pub struct RoleReply {
    pub id: String,
    pub code: String,
    pub name: String,
    pub is_protected: bool,
    pub permissions: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn to_permission_reply(permission: PermissionItem) -> PermissionReply {
    PermissionReply {
        code: permission.code,
        label: permission.label,
        group_name: permission.group_name,
        sort_order: permission.sort_order,
        assignable: permission.assignable,
    }
}
