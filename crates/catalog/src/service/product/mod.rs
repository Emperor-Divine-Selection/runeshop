mod build;
mod create;
mod edit;
mod lifecycle;
mod moderation;
mod public;
mod read;
mod sku;
mod support;
mod types;
mod validate;

pub use create::create_product;
pub use edit::{replace_attributes, replace_images, update_product};
pub use lifecycle::{archive_product, off_shelf_product, publish_product, restore_product};
pub use moderation::{allow_publish_product, force_off_shelf_product, list_moderation_logs};
pub use public::{get_public_product, list_public_products};
pub use read::{get_operator_product, get_product, list_operator_products, list_products};
pub use sku::{add_sku, delete_sku, update_sku, update_sku_price};
pub use types::*;

const MAX_NAME_CHARS: usize = 255;
const MAX_SUBTITLE_CHARS: usize = 255;
const MAX_SKU_CODE_CHARS: usize = 64;
const MAX_IMAGE_KEY_CHARS: usize = 255;
const MAX_MODERATION_REASON_CHARS: usize = 200;
