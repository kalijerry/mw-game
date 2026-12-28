//! 让求解器里的碰撞外形和质量跟上格子。
use super::*;
use rapier3d::prelude::{ColliderHandle, IVector};

impl World {
    /// 按当前格子更新碰撞外形和质量。
    pub(crate) fn attach(&mut self, id: CraftId) {
        if !self.patch_collider(id) {
            self.replace_collider(id);
        }
        let Some(craft) = self.crafts.get(&id) else {
            return;
        };
        if let Some(m) = craft.mass_properties() {
            let b = &mut self.bodies[craft.body];
            b.set_additional_mass_properties(m, true);
            b.recompute_mass_properties_from_colliders(&self.colliders);
        }
    }

    /// 只改变过的几格。大船整个重建外形要十几毫秒。
    ///
    /// 做不到时返回 `false`：还没有外形，或装甲凹陷让外形不是单纯的格子。
    fn patch_collider(&mut self, id: CraftId) -> bool {
        let Some(craft) = self.crafts.get_mut(&id) else {
            return false;
        };
        let dented = craft
            .armor
            .as_ref()
            .is_some_and(|a| !a.collider_state.committed().is_empty());
        let &[handle] = self.bodies[craft.body].colliders() else {
            return false;
        };
        let plain = self
            .colliders
            .get(handle)
            .is_some_and(|c| c.shape().as_voxels().is_some());
        if dented || !plain {
            return false;
        }
        let changed = std::mem::take(&mut craft.reshaped);
        if changed.is_empty() {
            return true;
        }
        let Some(voxels) = self
            .colliders
            .get_mut(handle)
            .and_then(|c| c.shape_mut().as_voxels_mut())
        else {
            return false;
        };
        for c in changed {
            let solid = craft.grid.get(c).is_some_and(|cell| cell.solid);
            voxels.set_voxel(IVector::new(c[0], c[1], c[2]), solid);
        }
        true
    }

    fn replace_collider(&mut self, id: CraftId) {
        let Some(craft) = self.crafts.get_mut(&id) else {
            return;
        };
        craft.reshaped.clear();
        let old: Vec<ColliderHandle> = self.bodies[craft.body].colliders().to_vec();
        for h in old {
            self.owners.remove(&h);
            self.colliders
                .remove(h, &mut self.islands, &mut self.bodies, &mut self.soft, true);
        }
        if let Some(c) = craft.collider() {
            let h = self
                .colliders
                .insert_with_parent(c, craft.body, &mut self.bodies);
            self.owners.insert(h, id);
        }
    }
}
