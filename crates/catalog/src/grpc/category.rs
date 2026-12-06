use tonic::{Request, Response, Status};

use super::common::{non_empty, ok_status, to_business_status, to_transport_status};
use super::{
    CategoryItem, CreateCategoryRequest, CreateCategoryResponse, DeleteCategoryRequest,
    DeleteCategoryResponse, ListCategoriesRequest, ListCategoriesResponse,
    ListMerchantCategoriesRequest, ListMerchantCategoriesResponse, MerchantCategoryNode,
    MoveCategoryRequest, MoveCategoryResponse, SetCategoryStatusRequest, SetCategoryStatusResponse,
    UpdateCategoryRequest, UpdateCategoryResponse,
};
use crate::model::sea_orm_active_enums::CategoryStatus;
use crate::service::category::{
    self as category_service, CategoryItem as CategoryItemData, CategoryNode as CategoryNodeData,
    CreateCategoryInput, UpdateCategoryInput,
};
use crate::state::CatalogState;

pub(super) async fn list_categories(
    state: &CatalogState,
    request: Request<ListCategoriesRequest>,
) -> Result<Response<ListCategoriesResponse>, Status> {
    let input = request.into_inner();
    let result = category_service::list(&state.db, non_empty(input.status)).await;

    match result {
        Ok(items) => Ok(Response::new(ListCategoriesResponse {
            status: Some(ok_status()),
            categories: items.into_iter().map(to_category_item).collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListCategoriesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(super) async fn create_category(
    state: &CatalogState,
    request: Request<CreateCategoryRequest>,
) -> Result<Response<CreateCategoryResponse>, Status> {
    let input = request.into_inner();
    let result = category_service::create(
        &state.db,
        CreateCategoryInput {
            parent_id: non_empty(input.parent_id),
            name: input.name,
            sort_order: input.sort_order,
        },
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(CreateCategoryResponse {
            status: Some(ok_status()),
            category: Some(to_category_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(CreateCategoryResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(super) async fn update_category(
    state: &CatalogState,
    request: Request<UpdateCategoryRequest>,
) -> Result<Response<UpdateCategoryResponse>, Status> {
    let input = request.into_inner();
    let result = category_service::update(
        &state.db,
        &input.category_id,
        UpdateCategoryInput {
            name: input.name,
            sort_order: input.sort_order,
        },
    )
    .await;

    match result {
        Ok(item) => Ok(Response::new(UpdateCategoryResponse {
            status: Some(ok_status()),
            category: Some(to_category_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(UpdateCategoryResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(super) async fn move_category(
    state: &CatalogState,
    request: Request<MoveCategoryRequest>,
) -> Result<Response<MoveCategoryResponse>, Status> {
    let input = request.into_inner();
    let result =
        category_service::move_category(&state.db, &input.category_id, non_empty(input.parent_id))
            .await;

    match result {
        Ok(item) => Ok(Response::new(MoveCategoryResponse {
            status: Some(ok_status()),
            category: Some(to_category_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(MoveCategoryResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(super) async fn set_category_status(
    state: &CatalogState,
    request: Request<SetCategoryStatusRequest>,
) -> Result<Response<SetCategoryStatusResponse>, Status> {
    let input = request.into_inner();
    let result =
        category_service::set_status(&state.db, &input.category_id, &input.category_status).await;

    match result {
        Ok(item) => Ok(Response::new(SetCategoryStatusResponse {
            status: Some(ok_status()),
            category: Some(to_category_item(item)),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(SetCategoryStatusResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(super) async fn delete_category(
    state: &CatalogState,
    request: Request<DeleteCategoryRequest>,
) -> Result<Response<DeleteCategoryResponse>, Status> {
    let input = request.into_inner();
    let result = category_service::delete(&state.db, &input.category_id).await;

    match result {
        Ok(()) => Ok(Response::new(DeleteCategoryResponse {
            status: Some(ok_status()),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(DeleteCategoryResponse {
                status: Some(status),
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

pub(super) async fn list_merchant_categories(
    state: &CatalogState,
    _request: Request<ListMerchantCategoriesRequest>,
) -> Result<Response<ListMerchantCategoriesResponse>, Status> {
    let result = category_service::merchant_tree(&state.db).await;

    match result {
        Ok(nodes) => Ok(Response::new(ListMerchantCategoriesResponse {
            status: Some(ok_status()),
            categories: nodes.into_iter().map(to_merchant_category_node).collect(),
        })),
        Err(err) => match to_business_status(&err) {
            Some(status) => Ok(Response::new(ListMerchantCategoriesResponse {
                status: Some(status),
                ..Default::default()
            })),
            None => Err(to_transport_status(err)),
        },
    }
}

fn to_merchant_category_node(node: CategoryNodeData) -> MerchantCategoryNode {
    MerchantCategoryNode {
        id: node.id.to_string(),
        name: node.name,
        sort_order: node.sort_order,
        is_leaf: node.is_leaf,
        children: node
            .children
            .into_iter()
            .map(to_merchant_category_node)
            .collect(),
    }
}

fn category_status_label(status: CategoryStatus) -> &'static str {
    match status {
        CategoryStatus::Active => "active",
        CategoryStatus::Disabled => "disabled",
    }
}

fn to_category_item(item: CategoryItemData) -> CategoryItem {
    CategoryItem {
        id: item.category.id.to_string(),
        parent_id: item
            .category
            .parent_id
            .map(|id| id.to_string())
            .unwrap_or_default(),
        name: item.category.name,
        sort_order: item.category.sort_order,
        category_status: category_status_label(item.category.status).to_owned(),
        child_count: item.child_count,
        product_count: item.product_count,
        created_at: item.category.created_at.to_rfc3339(),
        updated_at: item.category.updated_at.to_rfc3339(),
    }
}
