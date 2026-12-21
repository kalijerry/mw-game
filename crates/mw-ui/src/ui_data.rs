//! 界面读取的只读数据。

use mw_items::{ItemRegistry, RecipeRegistry};

/// 界面读取的只读数据。
#[derive(Clone, Copy)]
pub struct Data<'a> {
    pub items: &'a ItemRegistry,
    pub recipes: &'a RecipeRegistry,
}
