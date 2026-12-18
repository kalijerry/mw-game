//! 管线标签的世界状态：哪些格子有哪个标签，以及标签的名称、图标和颜色。
//!
//! 这里只是持有者。标签规则在 `mw-logistics`，选择界面在 `mw-ui`，
//! 外壳把界面的选择拆成普通参数交给 [`TagBoard::set_look`]。

use mw_logistics::tag::{Tag, TagMap};
use mw_logistics::tag_look::{LookError, TagLook, TagLooks};

/// 一个世界的标签地图与标签外观。
#[derive(Default)]
pub struct TagBoard {
    pub tags: TagMap,
    pub looks: TagLooks,
}

impl TagBoard {
    /// 记下玩家为 `tag` 选的名称、图标和颜色。名称过长或标签号为 0 时拒绝，原值不变。
    pub fn set_look(
        &mut self,
        tag: Tag,
        name: &str,
        icon: Option<u16>,
        color: Option<u8>,
    ) -> Result<(), LookError> {
        let name = name.to_owned();
        self.looks.set(tag, TagLook { name, icon, color })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_is_stored_and_bad_input_is_refused() {
        let mut b = TagBoard::default();
        b.set_look(3, "铁线", Some(5), None).unwrap();
        let l = b.looks.get(3).unwrap();
        assert_eq!((l.name.as_str(), l.icon, l.color), ("铁线", Some(5), None));
        assert_eq!(b.set_look(0, "x", None, None), Err(LookError::Untagged));
        let long = "字".repeat(25);
        assert_eq!(b.set_look(3, &long, None, None), Err(LookError::NameTooLong));
        assert_eq!(b.looks.get(3).unwrap().name, "铁线");
    }
}
