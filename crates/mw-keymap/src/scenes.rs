//! 按当前场景认键：保留键、跨场景放行的动作，以及给界面的查询。

use crate::{ActionDef, Keymap, Scene};

/// 保留键、放行与主要动作的登记，由底座在建表时填。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rules {
    reserved: Vec<String>,
    guarded: Vec<String>,
    shared: Vec<(String, Scene)>,
    primary: Vec<(Scene, Vec<String>)>,
}

impl Keymap {
    /// 保留一个固定键：只有全局动作能绑它。
    pub fn reserve(&mut self, chord: &str) {
        self.rules.reserved.push(chord.to_string());
    }

    /// 保护一个全局动作：它当前绑的键不让场景层占用，玩家改了键就跟着走。
    pub fn guard(&mut self, id: &str) {
        self.rules.guarded.push(id.to_string());
    }

    /// 这个键是否只归全局层。
    pub fn is_reserved(&self, chord: &str) -> bool {
        !chord.is_empty()
            && (self.rules.reserved.iter().any(|k| k == chord)
                || self
                    .rules
                    .guarded
                    .iter()
                    .any(|id| self.binding(id) == chord))
    }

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

    /// 处在 `scene` 时按下 `chord` 触发哪个动作。
    pub fn resolve(&self, chord: &str, scene: &Scene, flying: bool) -> Option<&ActionDef> {
        if self.is_reserved(chord) {
            return self.lookup(chord, &[Scene::Global]);
        }
        let layers = scene.layers(flying);
        let (own, below) = layers.split_at(1);
        self.lookup(chord, own)
            .or_else(|| {
                self.shared_in(scene)
                    .find(|a| !chord.is_empty() && self.binding(&a.id) == chord)
            })
            .or_else(|| self.lookup(chord, below))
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
}
