//! 将界面的 `UiAction::ChainCraft` 翻译为单机 `Action::ChainCraft` 与联机 `RemoteCmd`/`AuthorityCommand::ChainCraft`。

use mw_items::craft_plan::{ChainCraftSpec, MAX_CHAIN_CONTAINERS};
use mw_network::authority::AuthorityCommand;
use mw_play::{Action, RemoteCmd};
use mw_ui::UiAction;
use mw_world::Coord;

/// 将 `UiAction::ChainCraft` 翻译为单机原子动作 `Action::ChainCraft`。
///
/// 非 `ChainCraft` 或步骤/边长校验失败时返回 `None`。
pub fn chain_from_ui_action(action: &UiAction, containers: Vec<[Coord; 3]>) -> Option<Action> {
    let UiAction::ChainCraft(spec) = action else {
        return None;
    };
    chain_action(spec.clone(), containers)
}

/// 构造单机原子动作 `Action::ChainCraft`，自动截断候选容器并校验协议上限。
pub fn chain_action(mut spec: ChainCraftSpec, mut containers: Vec<[Coord; 3]>) -> Option<Action> {
    containers.truncate(MAX_CHAIN_CONTAINERS);
    spec.containers = containers;
    spec.validate_bounds().ok()?;
    Some(Action::ChainCraft(spec))
}

/// 将单机 `Action::ChainCraft` 转为联机 `RemoteCmd::ChainCraft`。
pub fn chain_remote_cmd(action: Action) -> Option<RemoteCmd> {
    let Action::ChainCraft(mut spec) = action else {
        return None;
    };
    spec.containers.truncate(MAX_CHAIN_CONTAINERS);
    spec.validate_bounds().ok()?;
    Some(RemoteCmd::ChainCraft(spec))
}

/// 直接将 `UiAction::ChainCraft` 翻译为线上权威命令 `AuthorityCommand::ChainCraft`。
pub fn chain_authority_cmd(
    action: &UiAction,
    containers: Vec<[Coord; 3]>,
) -> Option<AuthorityCommand> {
    let Action::ChainCraft(spec) = chain_from_ui_action(action, containers)? else {
        return None;
    };
    Some(AuthorityCommand::ChainCraft {
        dim: spec.dim,
        steps: spec
            .steps
            .into_iter()
            .map(|s| (s.recipe_id, s.runs))
            .collect(),
        containers: spec.containers,
        reuse_held: spec.reuse_held,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::craft_plan::ChainStepSpec;

    #[test]
    fn chain_craft_translates_between_ui_local_and_wire_command() {
        let spec = ChainCraftSpec {
            dim: 3,
            steps: vec![
                ChainStepSpec {
                    recipe_id: "base:plank".into(),
                    runs: 2,
                },
                ChainStepSpec {
                    recipe_id: "base:stick".into(),
                    runs: 1,
                },
            ],
            containers: vec![],
            reuse_held: true,
        };
        let ui = UiAction::ChainCraft(spec);
        let boxes: Vec<[Coord; 3]> = (0..12).map(|i| [i, 64, 0]).collect();
        let act = chain_from_ui_action(&ui, boxes.clone()).unwrap();
        let Action::ChainCraft(ref s) = act else {
            panic!("expected ChainCraft");
        };
        assert_eq!(s.containers.len(), MAX_CHAIN_CONTAINERS);
        let remote = chain_remote_cmd(act).unwrap();
        assert!(matches!(remote, RemoteCmd::ChainCraft(_)));
        let auth = chain_authority_cmd(&ui, boxes).unwrap();
        let wire = auth.encode().unwrap();
        assert_eq!(AuthorityCommand::decode(&wire).unwrap(), auth);
    }

    #[test]
    fn invalid_chain_craft_inputs_are_rejected() {
        let bad = ChainCraftSpec {
            dim: 2,
            steps: vec![],
            containers: vec![],
            reuse_held: true,
        };
        assert!(chain_action(bad, vec![]).is_none());
        assert!(chain_from_ui_action(&UiAction::Closed, vec![]).is_none());
    }
}
