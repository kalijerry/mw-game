//! 从有效衣橱层解析稳定标识，不读取资源文件。

use super::{valid_id, FigureBook, Outfit, Style};
use crate::voxel::figure::pack::style_from_key;
use std::sync::Arc;

const BUILTIN: &str = "builtin";
const BUILTIN_VERSION: &str = "1";

/// 一套可分享造型的稳定包名、条目名与资源版本。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutfitIdentity<'a> {
    /// 材质包标识。内置造型使用保留包名 `builtin`。
    pub pack: &'a str,
    /// 衣橱条目的标识。
    pub id: &'a str,
    /// 作者声明的资源版本，逐字节比对。
    pub version: &'a str,
}

#[derive(Debug)]
pub(super) struct PackSource {
    id: String,
    version: String,
}

impl PackSource {
    pub(super) fn new(id: &str, version: &str) -> Option<Self> {
        let mut bytes = version.bytes();
        let valid_version = (1..=32).contains(&version.len())
            && bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
            && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        (id != BUILTIN && valid_id(id) && valid_version).then(|| Self {
            id: id.into(),
            version: version.into(),
        })
    }
}

impl FigureBook {
    /// 查本机生效条目的分享标识。私有条目、失效选项和无版本条目没有分享标识。
    pub fn outfit_identity(&self, id: &str) -> Option<OutfitIdentity<'_>> {
        if let Some(style) = style_from_key(id) {
            return Some(OutfitIdentity {
                pack: BUILTIN,
                id: style.key(),
                version: BUILTIN_VERSION,
            });
        }
        let (key, entry) = self.wardrobe.get_key_value(id)?;
        let source = entry.source.as_ref()?;
        Some(OutfitIdentity {
            pack: &source.id,
            id: key,
            version: &source.version,
        })
    }

    /// 只解析观察者允许展示的选择。缺项、错包、错版本和拒绝显示都回退到锻炉技师。
    pub fn remote_outfit(
        &self,
        allowed: Option<OutfitIdentity<'_>>,
    ) -> (Style, Option<Arc<Outfit>>) {
        if let Some(look) = allowed.filter(|look| self.outfit_identity(look.id) == Some(*look)) {
            if let Some(style) = style_from_key(look.id) {
                return (style, None);
            }
            if let Some(outfit) = self.outfit(look.id) {
                return (outfit.style, Some(outfit.clone()));
            }
        }
        (Style::Smith, None)
    }
}
