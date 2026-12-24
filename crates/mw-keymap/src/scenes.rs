//! 按当前场景认键：跨场景放行的动作，以及给界面的查询。

use crate::{ActionDef, Keymap, Scene};

/// 放行与主要动作的登记，由底座在建表时填。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rules {
    shared: Vec<(String, Scene)>,
    primary: Vec<(Scene, Vec<String>)>,
}

impl Keymap {
    /// 让一个动作在另一个本来落不到它的场景里也生效，例如开车时仍能切视角。
    pub fn share(&mut self, id: &str, scene: Scene) {
        self.rules.shared.push((id.to_string(), scene));
    }

    /// 指定提示条在某场景优先列哪些动作。
    pub fn set_primary(&mut self, scene: Scene, ids: &[&str]) {
        self.rules.primary.retain(|p| p.0 != scene);
        let ids = ids.iter().map(|id| id.to_string()).collect();
        self.rules.primary.push((scene, ids));
    }

    /// 处在 `scene` 时按下 `chord` 触发哪个动作：玩家改过键的先认，其次本层、放行的、下层。
    pub fn resolve(&self, chord: &str, scene: &Scene, flying: bool) -> Option<&ActionDef> {
        let layers = scene.layers(flying);
        let level = |s: &Scene| {
            let s = s.clone();
            self.actions().filter(move |a| a.scene == s)
        };
        let ordered = level(&layers[0])
            .chain(self.shared_in(scene))
            .chain(layers[1..].iter().flat_map(level));
        self.pick(chord, ordered)
    }

    /// 处在 `scene` 时按得出来的动作：本层在前，键被上层占掉的和没绑键的不列。
    pub fn actions_in(&self, scene: &Scene, flying: bool) -> Vec<&ActionDef> {
        let layers = scene.layers(flying);
        let own = self.actions().filter(|a| a.scene == *scene);
        let below = layers[1..]
            .iter()
            .flat_map(|s| self.actions().filter(move |a| a.scene == *s));
        own.chain(self.shared_in(scene))
            .chain(below)
            .filter(|a| {
                self.resolve(self.binding(&a.id), scene, flying)
                    .is_some_and(|hit| hit.id == a.id)
            })
            .collect()
    }

    /// 处在 `scene` 时这个动作算不算可用：本层、放行到本层的、下层。不看绑没绑键。
    pub fn available(&self, id: &str, scene: &Scene, flying: bool) -> bool {
        self.action(id).is_some_and(|a| {
            scene.layers(flying).contains(&a.scene) || self.shared_in(scene).any(|s| s.id == id)
        })
    }

    /// 提示条该列的动作，至多 `max` 个：指定过就按指定的，否则取本场景自己的。
    pub fn primary(&self, scene: &Scene, flying: bool, max: usize) -> Vec<&ActionDef> {
        let usable = self.actions_in(scene, flying);
        let picked: Vec<_> = match self.rules.primary.iter().find(|p| p.0 == *scene) {
            Some((_, ids)) => ids
                .iter()
                .filter_map(|id| usable.iter().find(|a| a.id == *id).copied())
                .collect(),
            None => usable.into_iter().filter(|a| a.scene == *scene).collect(),
        };
        picked.into_iter().take(max).collect()
    }

    fn shared_in(&self, scene: &Scene) -> impl Iterator<Item = &ActionDef> + '_ {
        let scene = scene.clone();
        self.rules
            .shared
            .iter()
            .filter(move |(_, s)| *s == scene)
            .filter_map(|(id, _)| self.action(id))
    }

    /// 动作 `id` 是否被放行进了 `scene`。
    pub(crate) fn is_shared_in(&self, id: &str, scene: &Scene) -> bool {
        self.rules
            .shared
            .iter()
            .any(|(sid, s)| sid == id && s == scene)
    }
}
