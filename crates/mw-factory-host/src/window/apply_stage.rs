//! 从 `window` 拆出：`apply_stage`。

use super::*;

impl FactoryState {
    /// 把已核对的差量落到机器与发电机上，返回每条操作的实际件数（与差量同序）。
    /// 差量来自对同一状态的核对，件数应当全部到位；对不上时返回错误，已落的部分保留，
    /// 由宿主按错误处理（重放时视为日志与存档不一致）。
    pub fn apply_stage(&mut self, stage: &FactoryStage) -> Result<Vec<u32>, String> {
        let mut done = Vec::with_capacity(stage.ops().len());
        for a in stage.ops() {
            let op = &a.op;
            if op.kind == Kind::Haul {
                self.apply_move(at(op.pos), &op.item)?;
                done.push(1);
                continue;
            }
            if op.kind == Kind::Upgrade {
                // 只记下“这格马上换方块”，方块由宿主写进世界。
                self.industry.keep_on_swap(at(op.pos));
                done.push(1);
                continue;
            }
            if op.kind == Kind::Use {
                let pos = at(op.pos);
                let watched = self.rotate_camera(pos)? || self.cycle_monitor(pos)?;
                if !watched && !self.industry.use_block(pos) {
                    return Err(format!("{:?} 处的方块不响应使用", op.pos));
                }
                done.push(1);
                continue;
            }
            if op.kind == Kind::Configure {
                if op
                    .item
                    .starts_with(mw_mod_factory::compartment_spec::PREFIX)
                {
                    self.apply_compartment_config(at(op.pos), &op.item)?;
                    done.push(1);
                    continue;
                }
                if op.item.starts_with(mw_mod_factory::frequency::RECORD) {
                    let visit =
                        mw_mod_factory::frequency::Visit::logged(op).ok_or("同频日志无效")?;
                    self.frequencies.apply(visit, self.industry.items())?;
                    done.push(1);
                    continue;
                }
                if let Some(Some(toward)) = crate::parse_arrow(&op.item) {
                    self.point_arrow(at(op.pos), toward);
                    done.push(1);
                    continue;
                }
                if self.queue_label(at(op.pos), &op.item) {
                    done.push(1);
                    continue;
                }
                if let Some(key) = op.item.strip_prefix(crate::SITE_SPEC) {
                    self.press_site(at(op.pos), key)?;
                    done.push(1);
                    continue;
                }
                if let Some(spec) = op.item.strip_prefix(mw_mod_factory::SPECIMEN_LOG) {
                    let sites = self.sites.as_mut().ok_or("工厂线没有装配站点")?;
                    sites.apply_specimen(at(op.pos), spec)?;
                    done.push(1);
                    continue;
                }
                if let Some(on) = parse_switch(&op.item) {
                    if !self.set_plant_switch(at(op.pos), on) {
                        return Err(format!("{:?} 处不是厂房里的控制柜", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if let Some(set) = self.apply_order(at(op.pos), &op.item) {
                    set?;
                    done.push(1);
                    continue;
                }
                if let Some(ml_s) = parse_valve(&op.item) {
                    let factory = &mut self.industry.shop.factory;
                    if !crate::valve::set(&self.powerplants, factory, at(op.pos), ml_s) {
                        return Err(format!("{:?} 处没有能手动调的阀", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if let Some(any) = mw_mod_factory::parse_charge(&op.item) {
                    let factory = &mut self.industry.shop.factory;
                    if !self.storage.set_charge_from_any(factory, at(op.pos), any) {
                        return Err(format!("{:?} 处不是成形的储能阵列", op.pos));
                    }
                    done.push(1);
                    continue;
                }
                if mw_mod_camera::parse_spec(&op.item).is_some() {
                    self.camera_configure(at(op.pos), &op.item)?;
                    done.push(1);
                    continue;
                }
                self.industry.configure(at(op.pos), &op.item)?;
                done.push(1);
                continue;
            }
            if op.kind == Kind::Choose {
                let choice = mw_mod_factory::parse_recipe(&op.item).ok_or("配方编码不对")?;
                self.industry.set_machine_recipe(at(op.pos), choice)?;
                done.push(1);
                continue;
            }
            let id = item_id(self, &op.item).ok_or_else(|| format!("未知物品 {}", op.item))?;
            if op.kind == Kind::Take {
                let sites = self.sites.as_mut();
                if let Some(n) = sites.and_then(|s| s.tray_take(at(op.pos), id, op.n)) {
                    if n != op.n {
                        return Err(format!("{:?} 实际 {n} 件，差量记 {}", op.pos, op.n));
                    }
                    done.push(n);
                    continue;
                }
            }
            let n = match op.kind {
                Kind::Insert => Some(self.hand_in(at(op.pos), &op.item, op.n)?),
                Kind::Take => self
                    .industry
                    .with_machine(at(op.pos), |m| m.output.extract(id, op.n)),
                Kind::Withdraw => self
                    .industry
                    .with_machine(at(op.pos), |m| m.input.extract(id, op.n)),
                Kind::Fuel => {
                    let key = op.item.strip_prefix("base:").unwrap_or(&op.item);
                    Some(self.industry.add_fuel(at(op.pos), key, op.n))
                }
                Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade | Kind::Haul => {
                    unreachable!("选配方、使用与设置已在上面处理")
                }
            }
            .ok_or_else(|| format!("{:?} 处没有机器", op.pos))?;
            if n != op.n {
                return Err(format!("{:?} 实际 {n} 件，差量记 {}", op.pos, op.n));
            }
            done.push(n);
        }
        Ok(done)
    }
}
