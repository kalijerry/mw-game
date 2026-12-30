//! 让求解器里的碰撞外形和质量跟上格子。
use super::*;
use crate::armor_collider::dent_colliders;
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
    /// 装甲凹陷的格从体素里挖掉、另挂立方体；立方体少，每次整批换掉。
    /// 做不到时返回 `false`：还没有体素外形。
    fn patch_collider(&mut self, id: CraftId) -> bool {
        let Some(craft) = self.crafts.get_mut(&id) else {
            return false;
        };
        let handles: Vec<ColliderHandle> = self.bodies[craft.body].colliders().to_vec();
        let (voxels, cubes): (Vec<_>, Vec<_>) = handles.into_iter().partition(|&h| {
            self.colliders
                .get(h)
                .is_some_and(|c| c.shape().as_voxels().is_some())
        });
        let &[handle] = voxels.as_slice() else {
            return false;
        };
        let dents = dent_colliders(&craft.grid, craft.armor.as_ref());
        let mut changed = std::mem::take(&mut craft.reshaped);
        // 立方体的中心离自己那一格不到半格，取整就是原来凹着的格。
        changed.extend(cubes.iter().filter_map(|&h| {
            let at = self.colliders.get(h)?.position_wrt_parent()?.translation;
            Some([at.x, at.y, at.z].map(|v| v.floor() as i32))
        }));
        changed.extend(dents.keys().copied());
        // 没有要改的格就别借可变引用：物理引擎会当它改过。
        if !changed.is_empty() {
            let Some(shape) = self
                .colliders
                .get_mut(handle)
                .and_then(|c| c.shape_mut().as_voxels_mut())
            else {
                return false;
            };
            for c in changed {
                let solid = craft.grid.get(c).is_some_and(|cell| cell.solid);
                let at = IVector::new(c[0], c[1], c[2]);
                shape.set_voxel(at, solid && !dents.contains_key(&c));
            }
        }
        let body = craft.body;
        for h in cubes {
            self.owners.remove(&h);
            self.colliders
                .remove(h, &mut self.islands, &mut self.bodies, &mut self.soft, true);
        }
        for c in dents.into_values() {
            let h = self.colliders.insert_with_parent(c, body, &mut self.bodies);
            self.owners.insert(h, id);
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
        for c in craft.colliders() {
            let h = self
                .colliders
                .insert_with_parent(c, craft.body, &mut self.bodies);
            self.owners.insert(h, id);
        }
    }
}
