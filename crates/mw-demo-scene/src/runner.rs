//! 独立确定性小世界运行器：按真实规则推进、重置与任意步回溯。

use crate::actions::{apply_action, apply_insert, apply_order, settle_events};
use crate::error::SceneError;
use crate::rules::SceneRules;
use crate::scene::{CameraHint, DemoScene};
use crate::snapshot::{DroppedItemSnapshot, SceneSnapshot};
use crate::snapshot_build::capture_snapshot;
use mw_machine::{Factory, Plant};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockPos, Chunk, World, AIR};

/// 驱动单个 [`DemoScene`] 的独立小世界运行器。
pub struct SceneRunner {
    pub(crate) scene: DemoScene,
    pub(crate) rules: SceneRules,
    pub(crate) world: World,
    pub(crate) factory: Factory,
    pub(crate) clock_ms: u64,
    pub(crate) step_index: usize,
    pub(crate) dropped: Vec<DroppedItemSnapshot>,
}

impl SceneRunner {
    /// 校验场景、搭建独立小世界并完成初始态（步 0）结算。
    pub fn new(scene: DemoScene, rules: SceneRules) -> Result<Self, SceneError> {
        scene.validate()?;
        let (world, factory, dropped) = build_initial(&scene, &rules)?;
        Ok(Self {
            scene,
            rules,
            world,
            factory,
            clock_ms: 0,
            step_index: 0,
            dropped,
        })
    }

    /// 读取场景定义。
    pub fn scene(&self) -> &DemoScene {
        &self.scene
    }

    /// 读取当前已完成步数（0 为开场初始态）。
    pub fn step_index(&self) -> usize {
        self.step_index
    }

    /// 场景总步数。
    pub fn total_steps(&self) -> usize {
        self.scene.steps.len()
    }

    /// 当前游戏时钟（毫秒）。
    pub fn clock_ms(&self) -> u64 {
        self.clock_ms
    }

    /// 当前激活步骤的一句话说明；初始态为 `None`。
    pub fn current_caption(&self) -> Option<&str> {
        self.step_index
            .checked_sub(1)
            .and_then(|idx| self.scene.steps.get(idx))
            .map(|s| s.caption.as_str())
    }

    /// 当前激活步骤的镜头提示；初始态回退为第一步的镜头。
    pub fn current_camera(&self) -> Option<&CameraHint> {
        let idx = self.step_index.saturating_sub(1);
        self.scene.steps.get(idx).map(|s| &s.camera)
    }

    /// 向前执行一步；已到末尾时返回 `Ok(false)`。
    pub fn step_forward(&mut self) -> Result<bool, SceneError> {
        let Some(step) = self.scene.steps.get(self.step_index).cloned() else {
            return Ok(false);
        };
        for action in &step.actions {
            apply_action(
                action,
                &self.rules,
                &mut self.world,
                &mut self.factory,
                &mut self.dropped,
            )?;
        }
        let mut events = self.world.drain_events();
        settle_events(
            &self.world,
            &mut events,
            &mut self.factory,
            &self.rules,
            &mut self.dropped,
        );
        // 先在当前时刻结算一次，让动作产生的电网与机器状态立即可见。
        self.factory
            .tick_to(self.clock_ms)
            .map_err(|e| SceneError::Sim(e.to_owned()))?;
        advance_clock(
            &mut self.factory,
            &mut self.clock_ms,
            step.advance_ms,
            step.slice_ms,
        )?;
        self.step_index += 1;
        Ok(true)
    }

    /// 连续推进至最后一步。
    pub fn run_to_end(&mut self) -> Result<(), SceneError> {
        while self.step_forward()? {}
        Ok(())
    }

    /// 重置到开场初始态（步 0）。
    pub fn reset(&mut self) -> Result<(), SceneError> {
        self.rewind_to(0)
    }

    /// 后退一步；已在步 0 时返回 `Ok(false)`。
    pub fn step_back(&mut self) -> Result<bool, SceneError> {
        if self.step_index == 0 {
            return Ok(false);
        }
        self.rewind_to(self.step_index - 1)?;
        Ok(true)
    }

    /// 精确回溯或跳转到任意目标步 `target_step`（`0..=total_steps`）。
    ///
    /// 通过从初始状态重放到目标步实现，保证与初次顺序运行到该步的结果逐项一致。
    pub fn rewind_to(&mut self, target_step: usize) -> Result<(), SceneError> {
        if target_step > self.scene.steps.len() {
            return Err(SceneError::InvalidStep(format!(
                "目标步 {target_step} 超出总步数 {}",
                self.scene.steps.len()
            )));
        }
        let (world, factory, dropped) = build_initial(&self.scene, &self.rules)?;
        self.world = world;
        self.factory = factory;
        self.clock_ms = 0;
        self.step_index = 0;
        self.dropped = dropped;
        while self.step_index < target_step {
            self.step_forward()?;
        }
        Ok(())
    }

    /// 导出当前时刻的只读确定性快照。
    pub fn snapshot(&self) -> SceneSnapshot {
        capture_snapshot(self)
    }
}

fn build_initial(
    scene: &DemoScene,
    rules: &SceneRules,
) -> Result<(World, Factory, Vec<DroppedItemSnapshot>), SceneError> {
    let mut world = World::new();
    for chunk_pos in scene.bounds.chunks() {
        world.insert_chunk(chunk_pos, Chunk::filled(AIR));
    }
    world.drain_events();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    rules.install(&mut factory);
    let mut dropped = Vec::new();
    for b in &scene.initial_blocks {
        let block_id = rules.block_id(&b.block)?;
        world.set_block(BlockPos::new(b.pos[0], b.pos[1], b.pos[2]), block_id);
    }
    let mut events = world.drain_events();
    settle_events(&world, &mut events, &mut factory, rules, &mut dropped);
    for item in &scene.initial_items {
        apply_insert(item, rules, &mut factory)?;
    }
    for order in &scene.initial_orders {
        apply_order(order, rules, &world, &mut factory)?;
    }
    factory
        .tick_to(0)
        .map_err(|e| SceneError::Sim(e.to_owned()))?;
    Ok((world, factory, dropped))
}

fn advance_clock(
    factory: &mut Factory,
    clock_ms: &mut u64,
    advance_ms: u64,
    slice_ms: Option<u64>,
) -> Result<(), SceneError> {
    if advance_ms == 0 {
        return Ok(());
    }
    let target = clock_ms
        .checked_add(advance_ms)
        .ok_or_else(|| SceneError::Sim("游戏时钟溢出".into()))?;
    match slice_ms {
        Some(step) => {
            while *clock_ms < target {
                let next = (*clock_ms).saturating_add(step).min(target);
                factory
                    .tick_to(next)
                    .map_err(|e| SceneError::Sim(e.to_owned()))?;
                *clock_ms = next;
            }
        }
        None => {
            factory
                .tick_to(target)
                .map_err(|e| SceneError::Sim(e.to_owned()))?;
            *clock_ms = target;
        }
    }
    Ok(())
}
