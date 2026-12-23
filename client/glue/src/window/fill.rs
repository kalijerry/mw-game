//! 将界面的 `UiAction::FillRecipe` 翻译为单机 `Action::FillGrid` 与联机 `RemoteCmd`/`AuthorityCommand::FillGrid`。

use mw_network::authority::AuthorityCommand;
use mw_play::{Action, RemoteCmd};
use mw_ui::action::FillMode;
use mw_ui::UiAction;
use mw_world::Coord;

/// 单次原子配方填料允许携带的候选容器坐标上限，与服务端一致。
pub const MAX_FILL_CONTAINERS: usize = 8;

/// 将 `UiAction::FillRecipe` 翻译为单机原子动作 `Action::FillGrid`。
///
/// 非 `FillRecipe`、配方标识为空或含空白、合成格边长非法时返回 `None`。
pub fn fill_from_ui_action(action: &UiAction, containers: Vec<[Coord; 3]>) -> Option<Action> {
    let UiAction::FillRecipe {
        recipe_id,
        dim,
        mode,
    } = action
    else {
        return None;
    };
    fill_action(recipe_id.clone(), *dim, *mode, containers)
}

/// 构造单机原子动作 `Action::FillGrid`，自动截断候选容器至协议上限。
pub fn fill_action(
    recipe_id: String,
    dim: u8,
    mode: FillMode,
    mut containers: Vec<[Coord; 3]>,
) -> Option<Action> {
    if recipe_id.is_empty() || recipe_id.chars().any(char::is_whitespace) || !matches!(dim, 2 | 3) {
        return None;
    }
    containers.truncate(MAX_FILL_CONTAINERS);
    Some(Action::FillGrid {
        recipe_id,
        dim,
        mode,
        containers,
    })
}

/// 将单机 `Action::FillGrid` 转为联机 `RemoteCmd::FillGrid`。
pub fn fill_remote_cmd(action: Action) -> Option<RemoteCmd> {
    let Action::FillGrid {
        recipe_id,
        dim,
        mode,
        mut containers,
    } = action
    else {
        return None;
    };
    containers.truncate(MAX_FILL_CONTAINERS);
    Some(RemoteCmd::FillGrid {
        recipe_id,
        dim,
        mode: mode.code(),
        containers,
    })
}

/// 直接将 `UiAction::FillRecipe` 翻译为线上权威命令 `AuthorityCommand::FillGrid`。
pub fn fill_authority_cmd(
    action: &UiAction,
    containers: Vec<[Coord; 3]>,
) -> Option<AuthorityCommand> {
    let Action::FillGrid {
        recipe_id,
        dim,
        mode,
        containers,
    } = fill_from_ui_action(action, containers)?
    else {
        return None;
    };
    Some(AuthorityCommand::FillGrid {
        recipe_id,
        dim,
        mode: mode.code(),
        containers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_recipe_translates_to_local_action_and_online_command() {
        let ui = UiAction::FillRecipe {
            recipe_id: "base:workbench".into(),
            dim: 3,
            mode: FillMode::MaxBatch,
        };
        let boxes: Vec<[Coord; 3]> = (0..12).map(|i| [i, 64, 0]).collect();
        let act = fill_from_ui_action(&ui, boxes.clone()).unwrap();
        let Action::FillGrid {
            recipe_id,
            dim,
            mode,
            containers,
        } = act.clone()
        else {
            panic!("expected FillGrid");
        };
        assert_eq!(recipe_id, "base:workbench");
        assert_eq!(dim, 3);
        assert_eq!(mode, FillMode::MaxBatch);
        assert_eq!(containers.len(), MAX_FILL_CONTAINERS);

        let remote = fill_remote_cmd(act).unwrap();
        assert_eq!(
            remote,
            RemoteCmd::FillGrid {
                recipe_id: "base:workbench".into(),
                dim: 3,
                mode: FillMode::MaxBatch.code(),
                containers: containers.clone(),
            }
        );

        let auth = fill_authority_cmd(&ui, boxes).unwrap();
        let wire = auth.encode().unwrap();
        assert_eq!(AuthorityCommand::decode(&wire).unwrap(), auth);
    }

    #[test]
    fn invalid_fill_recipe_inputs_are_rejected() {
        assert!(fill_action(String::new(), 2, FillMode::Once, vec![]).is_none());
        assert!(fill_action("bad id".into(), 2, FillMode::Once, vec![]).is_none());
        assert!(fill_action("ok".into(), 4, FillMode::Once, vec![]).is_none());
        assert!(fill_from_ui_action(&UiAction::Closed, vec![]).is_none());
    }
}
