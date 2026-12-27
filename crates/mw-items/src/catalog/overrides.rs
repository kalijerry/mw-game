//! 对已收的配方打一层差异：删除、原位替换、追加。给“同一套内容、另一套配方”的版本用。

use std::collections::HashSet;

use serde::Deserialize;

use super::Catalog;
use crate::recipe_data::Entry;
use crate::DataError;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overrides {
    #[serde(default)]
    remove: Vec<String>,
    #[serde(default)]
    replace: Vec<Entry>,
    #[serde(default)]
    add: Vec<Entry>,
}

impl Catalog {
    /// 应用一份 `{"remove":[标识],"replace":[配方],"add":[配方]}` 差异，三项都可省略。
    ///
    /// `replace` 保留原配方在表里的位置；`add` 接在末尾。删除或替换不存在的标识、
    /// 追加已有的标识、同一标识在一份差异里出现两次都报错，原表改名后差异不会悄悄失效。
    /// `add` 里的无序配方可带 `"choose": k`，从配料里任选 k 种都能合成，
    /// 展开成 `标识.序号` 的若干条。
    /// 出错时目录保持原样。配料和成品能否解析在 [`Catalog::build`] 时检查。
    pub fn apply_overrides(&mut self, json: &str) -> Result<(), DataError> {
        let mut o: Overrides = serde_json::from_str(json)?;
        let mut add = Vec::new();
        for entry in std::mem::take(&mut o.add) {
            add.extend(super::choose::expand(entry)?);
        }
        o.add = add;
        let mut seen = HashSet::new();
        let old = o.remove.iter().map(|id| (id, true));
        let old = old.chain(o.replace.iter().map(|e| (&e.id, true)));
        for (id, existing) in old.chain(o.add.iter().map(|e| (&e.id, false))) {
            if !seen.insert(id.as_str()) {
                return Err(DataError(format!("配方差异里重复出现：{id}")));
            }
            if self.recipe_ids.contains(id) != existing {
                let why = if existing { "没有" } else { "已经有" };
                return Err(DataError(format!("配方差异对不上，原表{why}：{id}")));
            }
        }
        for entry in o.replace {
            if let Some(slot) = self.recipes.iter_mut().find(|r| r.id == entry.id) {
                *slot = entry;
            }
        }
        for id in &o.remove {
            self.drop_recipe(id);
        }
        for entry in o.add {
            self.recipe_ids.insert(entry.id.clone());
            self.recipes.push(entry);
        }
        Ok(())
    }
}
