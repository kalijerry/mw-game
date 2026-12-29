//! 演示场景静态校验：版本、必填字段、边界范围、坐标归属与镜头参数。

use crate::error::SceneError;
use crate::scene::{DemoScene, DemoStep, SceneAction, MAX_SCENE_CHUNKS, SCENE_FORMAT_VERSION};
use mw_world::Coord;
use std::collections::BTreeSet;

pub(crate) fn validate_scene(scene: &DemoScene) -> Result<(), SceneError> {
    if scene.version != SCENE_FORMAT_VERSION {
        return Err(SceneError::InvalidScene(format!(
            "不支持的场景版本 {}，期望 {SCENE_FORMAT_VERSION}",
            scene.version
        )));
    }
    for (label, value) in [
        ("id", scene.id.as_str()),
        ("title", scene.title.as_str()),
        ("subject", scene.subject.as_str()),
    ] {
        if value.trim().is_empty() {
            return Err(SceneError::InvalidScene(format!("{label} 不能为空")));
        }
    }
    let chunks = scene
        .bounds
        .chunk_count()
        .ok_or_else(|| SceneError::InvalidScene("场景边界 min/max 不合法".into()))?;
    if chunks > MAX_SCENE_CHUNKS {
        return Err(SceneError::InvalidScene(format!(
            "场景覆盖 {chunks} 个区块，超过上限 {MAX_SCENE_CHUNKS}"
        )));
    }
    let check_pos = |pos: [Coord; 3]| -> Result<(), SceneError> {
        if !scene.bounds.contains(pos) {
            return Err(SceneError::OutOfBounds(pos));
        }
        Ok(())
    };
    let mut block_positions = BTreeSet::new();
    for b in &scene.initial_blocks {
        check_pos(b.pos)?;
        if !block_positions.insert(b.pos) {
            return Err(SceneError::InvalidScene(format!(
                "initial_blocks 存在重复坐标：{:?}",
                b.pos
            )));
        }
    }
    for i in &scene.initial_items {
        check_pos(i.pos)?;
    }
    let mut order_positions = BTreeSet::new();
    for o in &scene.initial_orders {
        check_pos(o.pos)?;
        if !order_positions.insert(o.pos) {
            return Err(SceneError::InvalidScene(format!(
                "initial_orders 存在重复坐标：{:?}",
                o.pos
            )));
        }
    }
    let mut seen = BTreeSet::new();
    for step in &scene.steps {
        validate_step(step, &mut seen, &check_pos)?;
    }
    Ok(())
}

fn validate_step(
    step: &DemoStep,
    seen: &mut BTreeSet<String>,
    check_pos: &impl Fn([Coord; 3]) -> Result<(), SceneError>,
) -> Result<(), SceneError> {
    if step.id.trim().is_empty() || !seen.insert(step.id.clone()) {
        return Err(SceneError::InvalidStep(format!(
            "步骤标识为空或重复：{}",
            step.id
        )));
    }
    if step.caption.trim().is_empty() {
        return Err(SceneError::InvalidStep(format!(
            "步骤 {} 缺少一句话说明",
            step.id
        )));
    }
    let cam = &step.camera;
    check_pos(cam.focus)?;
    for &p in &cam.highlight {
        check_pos(p)?;
    }
    if !cam.yaw_deg.is_finite()
        || !cam.pitch_deg.is_finite()
        || !cam.distance.is_finite()
        || cam.distance <= 0.0
    {
        return Err(SceneError::InvalidStep(format!(
            "步骤 {} 的镜头参数无效",
            step.id
        )));
    }
    if step.slice_ms == Some(0) {
        return Err(SceneError::InvalidStep(format!(
            "步骤 {} 的 slice_ms 不能为 0",
            step.id
        )));
    }
    for action in &step.actions {
        let pos = match action {
            SceneAction::PlaceBlock { pos, .. }
            | SceneAction::RemoveBlock { pos }
            | SceneAction::InsertItem { pos, .. }
            | SceneAction::SetOrder { pos, .. }
            | SceneAction::CancelOrder { pos } => *pos,
        };
        check_pos(pos)?;
    }
    Ok(())
}
