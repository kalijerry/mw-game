//! 场景页签和列表里的行：本场景的动作、继承下来的动作、写死不可改的键。

use mw_keymap::{ActionDef, Ride, Scene};

use super::KeysPage;
use crate::settings::Settings;

/// 场景页签。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    All,
    Global,
    Play,
    Flight,
    Ground,
    Water,
    Air,
    Console,
    Map,
    Window,
    Tool,
    Debug,
}

/// 全部页签，按显示顺序。
pub(crate) const TABS: [Tab; 12] = [
    Tab::All,
    Tab::Global,
    Tab::Play,
    Tab::Flight,
    Tab::Ground,
    Tab::Water,
    Tab::Air,
    Tab::Console,
    Tab::Map,
    Tab::Window,
    Tab::Tool,
    Tab::Debug,
];

impl Tab {
    /// 页签代表的场景；“全部”不对应任何场景，工具页用空名代表所有工具。
    pub(crate) fn scene(self) -> Option<Scene> {
        Some(match self {
            Tab::All => return None,
            Tab::Global => Scene::Global,
            Tab::Play => Scene::Play,
            Tab::Flight => Scene::Flight,
            Tab::Ground => Scene::Vehicle(Ride::Ground),
            Tab::Water => Scene::Vehicle(Ride::Water),
            Tab::Air => Scene::Vehicle(Ride::Air),
            Tab::Console => Scene::Console,
            Tab::Map => Scene::Map,
            Tab::Window => Scene::Window,
            Tab::Tool => Scene::Tool(String::new()),
            Tab::Debug => Scene::Debug,
        })
    }

    /// 这个场景的动作是否算本页自己的。
    pub(crate) fn holds(self, scene: &Scene) -> bool {
        match self {
            Tab::All => true,
            Tab::Tool => matches!(scene, Scene::Tool(_)),
            _ => self.scene().as_ref() == Some(scene),
        }
    }

    /// 动作所在场景对应的页签。
    pub(crate) fn of(scene: &Scene) -> Option<Tab> {
        TABS.into_iter().skip(1).find(|t| t.holds(scene))
    }

    pub(crate) fn label_key(self) -> &'static str {
        match self {
            Tab::All => "key.scene.all",
            Tab::Global => "key.scene.global",
            Tab::Play => "key.scene.play",
            Tab::Flight => "key.scene.flight",
            Tab::Ground => "key.scene.ground",
            Tab::Water => "key.scene.water",
            Tab::Air => "key.scene.air",
            Tab::Console => "key.scene.console",
            Tab::Map => "key.scene.map",
            Tab::Window => "key.scene.window",
            Tab::Tool => "key.scene.tool",
            Tab::Debug => "key.scene.debug",
        }
    }
}

/// 写死、设置页只展示的键：名称和键名都是语言条目。
#[derive(Debug)]
pub(crate) struct Fixed {
    pub name: &'static str,
    pub keys: &'static str,
    /// 在键盘图上点中这些键时列出本行。
    codes: &'static [&'static str],
}

const FIXED: [Fixed; 2] = [
    Fixed {
        name: "key.page.fixed.menu",
        keys: "key.page.fixed.menu_keys",
        codes: &["Escape"],
    },
    Fixed {
        name: "key.page.fixed.edit",
        keys: "key.page.fixed.edit_keys",
        codes: &[],
    },
];

/// 列表里的一行。
#[derive(Clone, Copy, Debug)]
pub(crate) enum Row<'a> {
    Action(&'a ActionDef),
    Fixed(&'static Fixed),
}

impl KeysPage {
    /// 本局可见的全部动作。
    pub(crate) fn shown<'a>(&self, s: &'a Settings) -> impl Iterator<Item = &'a ActionDef> {
        let hide_recipes = !self.show_recipes;
        let recipes_id = hide_recipes.then(|| crate::keybinds::Action::Recipes.id());
        s.keys.keymap().actions().filter(move |a| {
            !hide_recipes
                || (Some(&a.id) != recipes_id.as_ref()
                    && crate::keybinds::LookupAction::from_id(&a.id).is_none())
        })
    }

    /// 本页场景里按得到、但属于别的场景的动作。
    pub(crate) fn inherited<'a>(&self, s: &'a Settings) -> Vec<&'a ActionDef> {
        let Some(scene) = self.tab.scene() else {
            return Vec::new();
        };
        let below = s.keys.keymap().actions_in(&scene, false);
        self.shown(s)
            .filter(|a| !self.tab.holds(&a.scene) && below.iter().any(|b| b.id == a.id))
            .collect()
    }

    /// 页签、搜索词、点中的键和“只看冲突”筛过的行：本场景的在前，继承的在后。
    pub(crate) fn rows<'a>(&self, s: &'a Settings) -> Vec<Row<'a>> {
        let map = s.keys.keymap();
        let want = self.search.to_lowercase();
        let found = |text: &str| text.to_lowercase().contains(&want);
        // 名称认汉字、全拼和首字母；按键名按字面找。
        let named = |key: &str| mw_items::name_matches(&crate::i18n::tr(key), &want);
        let keep = |a: &&ActionDef| {
            self.key_filter
                .is_none_or(|k| mw_keymap::split_chord(map.binding(&a.id)).3 == k)
                && (want.is_empty()
                    || named(&a.name)
                    || found(&crate::keybinds::key_label(map.binding(&a.id))))
        };
        // 冲突只算本场景自己的（含和全局撞的），继承来的不列。
        let own = self
            .shown(s)
            .filter(|a| self.tab.holds(&a.scene))
            .filter(|a| !self.only_conflicts || !map.conflicts(&a.id).is_empty())
            .filter(keep)
            .map(Row::Action);
        let below = self
            .inherited(s)
            .into_iter()
            .filter(|_| !self.only_conflicts)
            .filter(keep)
            .map(Row::Action);
        let fixed = FIXED
            .iter()
            .filter(|_| !self.only_conflicts)
            .filter(|f| self.key_filter.is_none_or(|k| f.codes.contains(&k)))
            .filter(|f| want.is_empty() || named(f.name))
            .map(Row::Fixed);
        match self.tab {
            // 通用页短，写死的键放最前，一眼能看到。
            Tab::Global => fixed.chain(own).chain(below).collect(),
            Tab::All => own.chain(fixed).collect(),
            _ => own.chain(below).collect(),
        }
    }
}
