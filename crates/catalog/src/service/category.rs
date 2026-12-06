use std::collections::{HashMap, HashSet};

use sea_orm::{ConnectionTrait, DatabaseConnection};
use uuid::Uuid;

use crate::model::categories::Model;
use crate::model::sea_orm_active_enums::CategoryStatus;
use crate::service::error::ServiceError;
use crate::store::category::{self, NewCategory};

const MAX_NAME_CHARS: usize = 64;
const MAX_DEPTH: usize = 3;

#[derive(Debug)]
pub struct CreateCategoryInput {
    pub parent_id: Option<String>,
    pub name: String,
    pub sort_order: i32,
}

#[derive(Debug)]
pub struct UpdateCategoryInput {
    pub name: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug)]
pub struct CategoryItem {
    pub category: Model,
    pub child_count: u64,
    pub product_count: i64,
}

pub async fn list(
    db: &DatabaseConnection,
    status: Option<String>,
) -> Result<Vec<CategoryItem>, ServiceError> {
    let status = parse_status(status)?;
    let categories = category::find_all(db).await?;

    let mut child_counts: HashMap<Uuid, u64> = HashMap::new();
    for item in &categories {
        if let Some(parent_id) = item.parent_id {
            *child_counts.entry(parent_id).or_default() += 1;
        }
    }

    let ids = categories.iter().map(|item| item.id).collect::<Vec<_>>();
    let product_counts = category::count_products_by_category_ids(db, &ids).await?;
    let product_map = product_counts
        .into_iter()
        .map(|item| (item.category_id, item.product_count))
        .collect::<HashMap<_, _>>();

    let mut items = categories
        .into_iter()
        .filter(|item| match &status {
            Some(status) => item.status == *status,
            None => true,
        })
        .map(|item| CategoryItem {
            child_count: child_counts.get(&item.id).copied().unwrap_or(0),
            product_count: product_map.get(&item.id).copied().unwrap_or(0),
            category: item,
        })
        .collect::<Vec<_>>();

    items.sort_by(|left, right| {
        left.category
            .parent_id
            .cmp(&right.category.parent_id)
            .then(left.category.sort_order.cmp(&right.category.sort_order))
            .then(left.category.name.cmp(&right.category.name))
    });

    Ok(items)
}

pub async fn create(
    db: &DatabaseConnection,
    input: CreateCategoryInput,
) -> Result<CategoryItem, ServiceError> {
    let name = normalize_name(&input.name)?;
    if input.sort_order < 0 {
        return Err(invalid_sort_order());
    }

    let parent_id = parse_optional_uuid(input.parent_id, "父类目编号")?;
    let categories = category::find_all(db).await?;

    if let Some(parent_id) = parent_id {
        let parent = categories
            .iter()
            .find(|item| item.id == parent_id)
            .ok_or_else(|| ServiceError::InvalidParams("父类目不存在".to_owned()))?;

        if !effective_active(&categories, parent.id) {
            return Err(ServiceError::InvalidParams("父类目已停用".to_owned()));
        }
        if depth_of(&categories, parent.id) + 1 > MAX_DEPTH {
            return Err(ServiceError::InvalidParams(format!(
                "类目最多 {MAX_DEPTH} 级"
            )));
        }
    }

    if category::find_by_parent_and_name(db, parent_id, &name)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict("同级类目已存在".to_owned()));
    }

    let category = category::create(
        db,
        NewCategory {
            id: Uuid::now_v7(),
            parent_id,
            name,
            sort_order: input.sort_order,
        },
    )
    .await?;

    get_item(db, category.id).await
}

pub async fn update(
    db: &DatabaseConnection,
    raw_id: &str,
    input: UpdateCategoryInput,
) -> Result<CategoryItem, ServiceError> {
    let id = parse_uuid(raw_id, "类目编号")?;
    let current = category::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    let name = match input.name {
        Some(raw) => normalize_name(&raw)?,
        None => current.name.clone(),
    };
    let sort_order = input.sort_order.unwrap_or(current.sort_order);
    if sort_order < 0 {
        return Err(invalid_sort_order());
    }

    if name != current.name {
        if let Some(existing) =
            category::find_by_parent_and_name(db, current.parent_id, &name).await?
        {
            if existing.id != id {
                return Err(ServiceError::Conflict("同级类目已存在".to_owned()));
            }
        }
    }

    let category = category::update_fields(db, id, &name, sort_order)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    get_item(db, category.id).await
}

pub async fn move_category(
    db: &DatabaseConnection,
    raw_id: &str,
    raw_parent_id: Option<String>,
) -> Result<CategoryItem, ServiceError> {
    let id = parse_uuid(raw_id, "类目编号")?;
    let current = category::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    let new_parent_id = parse_optional_uuid(raw_parent_id, "父类目编号")?;
    if new_parent_id == Some(id) {
        return Err(ServiceError::InvalidParams(
            "不能把类目移到自己下面".to_owned(),
        ));
    }

    let categories = category::find_all(db).await?;

    if let Some(parent_id) = new_parent_id {
        let parent = categories
            .iter()
            .find(|item| item.id == parent_id)
            .ok_or_else(|| ServiceError::InvalidParams("父类目不存在".to_owned()))?;

        if !effective_active(&categories, parent.id) {
            return Err(ServiceError::InvalidParams("父类目已停用".to_owned()));
        }

        let subtree = collect_subtree_ids(&categories, id);
        if subtree.contains(&parent_id) {
            return Err(ServiceError::InvalidParams(
                "不能把类目移到自己的子孙下面".to_owned(),
            ));
        }

        let new_depth = depth_of(&categories, parent_id) + 1;
        let height = subtree_height(&categories, id);
        if new_depth + height - 1 > MAX_DEPTH {
            return Err(ServiceError::InvalidParams(format!(
                "移动后超过 {MAX_DEPTH} 级"
            )));
        }
    }

    if let Some(existing) =
        category::find_by_parent_and_name(db, new_parent_id, &current.name).await?
    {
        if existing.id != id {
            return Err(ServiceError::Conflict(
                "目标父类目下已存在同名类目".to_owned(),
            ));
        }
    }

    let category = category::move_to(db, id, new_parent_id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    get_item(db, category.id).await
}

pub async fn set_status(
    db: &DatabaseConnection,
    raw_id: &str,
    raw_status: &str,
) -> Result<CategoryItem, ServiceError> {
    let id = parse_uuid(raw_id, "类目编号")?;
    let current = category::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    let status = match raw_status {
        "active" => CategoryStatus::Active,
        "disabled" => CategoryStatus::Disabled,
        _ => return Err(ServiceError::InvalidParams("状态值不正确".to_owned())),
    };

    if status == CategoryStatus::Active {
        if let Some(parent_id) = current.parent_id {
            let categories = category::find_all(db).await?;
            if !effective_active(&categories, parent_id) {
                return Err(ServiceError::InvalidParams(
                    "父类目未启用，不能启用子类目".to_owned(),
                ));
            }
        }
    }

    let category = category::set_status(db, id, status)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    get_item(db, category.id).await
}

pub async fn delete(db: &DatabaseConnection, raw_id: &str) -> Result<(), ServiceError> {
    let id = parse_uuid(raw_id, "类目编号")?;
    category::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;

    if category::count_children(db, id).await? > 0 {
        return Err(ServiceError::StateChanged("请先删除子类目".to_owned()));
    }
    if category::count_products_for_category(db, id).await? > 0 {
        return Err(ServiceError::StateChanged(
            "类目下还有商品，不能删除".to_owned(),
        ));
    }

    category::delete(db, id).await?;
    Ok(())
}

pub async fn get_item(db: &DatabaseConnection, id: Uuid) -> Result<CategoryItem, ServiceError> {
    let category = category::find_by_id(db, id)
        .await?
        .ok_or_else(|| ServiceError::StateChanged("类目不存在".to_owned()))?;
    let child_count = category::count_children(db, id).await?;
    let product_count = category::count_products_for_category(db, id).await? as i64;

    Ok(CategoryItem {
        category,
        child_count,
        product_count,
    })
}

/// 自己 active 且所有祖先都 active。
pub fn effective_active(categories: &[Model], id: Uuid) -> bool {
    let mut current_id = Some(id);
    let mut guard = 0;

    while let Some(current_id_value) = current_id {
        guard += 1;
        if guard > categories.len() {
            return false;
        }

        let Some(item) = categories.iter().find(|item| item.id == current_id_value) else {
            return false;
        };
        if item.status != CategoryStatus::Active {
            return false;
        }

        current_id = item.parent_id;
    }

    true
}

pub async fn load_effective_active_ids<C: ConnectionTrait>(
    db: &C,
) -> Result<HashSet<Uuid>, ServiceError> {
    let categories = category::find_all(db).await?;
    Ok(categories
        .iter()
        .filter(|item| effective_active(&categories, item.id))
        .map(|item| item.id)
        .collect())
}

#[derive(Debug)]
pub struct CategoryNode {
    pub id: Uuid,
    pub name: String,
    pub sort_order: i32,
    pub is_leaf: bool,
    pub children: Vec<CategoryNode>,
}

/// 商家端类目树：只包含 effective active 的类目。
pub async fn merchant_tree(db: &DatabaseConnection) -> Result<Vec<CategoryNode>, ServiceError> {
    let categories = category::find_all(db).await?;
    Ok(build_nodes(&categories, None))
}

fn build_nodes(categories: &[Model], parent_id: Option<Uuid>) -> Vec<CategoryNode> {
    let mut nodes = categories
        .iter()
        .filter(|item| item.parent_id == parent_id)
        .filter(|item| effective_active(categories, item.id))
        .map(|item| {
            let children = build_nodes(categories, Some(item.id));
            CategoryNode {
                id: item.id,
                name: item.name.clone(),
                sort_order: item.sort_order,
                is_leaf: children.is_empty(),
                children,
            }
        })
        .collect::<Vec<_>>();

    nodes.sort_by(|left, right| {
        left.sort_order
            .cmp(&right.sort_order)
            .then(left.name.cmp(&right.name))
    });

    nodes
}

fn normalize_name(raw: &str) -> Result<String, ServiceError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ServiceError::InvalidParams("类目名不能为空".to_owned()));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ServiceError::InvalidParams(format!(
            "类目名不能超过 {MAX_NAME_CHARS} 个字符"
        )));
    }
    Ok(name.to_owned())
}

fn invalid_sort_order() -> ServiceError {
    ServiceError::InvalidParams("排序值不能为负".to_owned())
}

fn parse_status(raw: Option<String>) -> Result<Option<CategoryStatus>, ServiceError> {
    let Some(raw) = normalize_optional(raw) else {
        return Ok(None);
    };

    match raw.as_str() {
        "active" => Ok(Some(CategoryStatus::Active)),
        "disabled" => Ok(Some(CategoryStatus::Disabled)),
        _ => Err(ServiceError::InvalidParams("状态值不正确".to_owned())),
    }
}

fn parse_optional_uuid(raw: Option<String>, label: &str) -> Result<Option<Uuid>, ServiceError> {
    match normalize_optional(raw) {
        Some(value) => Ok(Some(parse_uuid(&value, label)?)),
        None => Ok(None),
    }
}

fn parse_uuid(raw: &str, label: &str) -> Result<Uuid, ServiceError> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| ServiceError::InvalidParams(format!("{label}格式不正确")))
}

fn depth_of(categories: &[Model], id: Uuid) -> usize {
    let mut depth = 1;
    let mut current = categories.iter().find(|item| item.id == id);
    let mut guard = 0;

    while let Some(item) = current {
        let Some(parent_id) = item.parent_id else {
            break;
        };
        depth += 1;
        guard += 1;
        if guard > categories.len() {
            break;
        }
        current = categories
            .iter()
            .find(|candidate| candidate.id == parent_id);
    }

    depth
}

fn subtree_height(categories: &[Model], root_id: Uuid) -> usize {
    let mut max_height = 1;
    let mut visited = HashSet::new();
    let mut stack = vec![(root_id, 1usize)];

    while let Some((current, level)) = stack.pop() {
        if !visited.insert(current) {
            continue;
        }
        max_height = max_height.max(level);

        for child in categories
            .iter()
            .filter(|item| item.parent_id == Some(current))
        {
            stack.push((child.id, level + 1));
        }
    }

    max_height
}

fn collect_subtree_ids(categories: &[Model], root_id: Uuid) -> HashSet<Uuid> {
    let mut ids = HashSet::from([root_id]);
    let mut stack = vec![root_id];

    while let Some(current) = stack.pop() {
        for child in categories
            .iter()
            .filter(|item| item.parent_id == Some(current))
        {
            if ids.insert(child.id) {
                stack.push(child.id);
            }
        }
    }

    ids
}

fn normalize_optional(raw: Option<String>) -> Option<String> {
    raw.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
