//! 死亡重生和换维度。

use crate::side::{Seen, Side};
use mw_play::DamageSource;

fn done(side: &mut Side) -> Seen {
    side.see_bag();
    std::mem::take(&mut side.seen)
}

/// 死一次，再重生。旧单机和服务端都有“杀死自己”的指令。
fn die_and_respawn(side: &mut Side, label: &str) {
    match &side.net {
        Some(net) => net.server_command("/kill".into()),
        None => {
            side.game.apply_damage(DamageSource::Command, u32::MAX);
        }
    }
    side.until("死了", |s| {
        s.game.vitals_view().health == 0 || s.net.as_ref().is_some_and(|n| n.died.is_some())
    });
    side.settle();
    side.note(&format!("{label}：死后背包里的泥土"), side.count("dirt"));
    if side.net.is_some() {
        assert!(side.game.request_remote_respawn(), "服务端认为人还活着");
    } else {
        assert!(side.game.respawn());
    }
    side.until("活过来", |s| s.game.vitals_view().health > 0);
    side.settle();
    side.settle();
    side.note(
        &format!("{label}：重生后生命"),
        side.game.vitals_view().health,
    );
    side.note(&format!("{label}：重生后离场地"), side.from_origin());
}

pub fn dying_drops_the_bag_and_respawns_at_spawn(side: &mut Side) -> Seen {
    side.hold("dirt", 5);
    side.walk(6);
    die_and_respawn(side, "第一次");
    // 走回去能不能看到遗物。
    side.see_block("遗物处", [0, 0, -1]);
    side.see_block("遗物处二", [0, 0, -2]);
    done(side)
}

pub fn a_bed_binds_the_respawn_point(side: &mut Side) -> Seen {
    for dz in -5..=2 {
        side.set([0, -1, dz], "base:stone");
        side.set([0, 0, dz], "base:air");
        side.set([0, 1, dz], "base:air");
    }
    side.hold("bed", 1);
    side.aim([0.5, 0.0, -1.5]);
    side.click();
    side.see_block("床", [0, 0, -2]);
    side.time("night");
    side.aim([0.5, 0.3, -1.5]);
    side.click();
    side.settle();
    side.settle();
    side.note("睡完是否还是夜里", side.game.environment_view().is_night);
    die_and_respawn(side, "睡过以后");
    side.see_block("床还在", [0, 0, -2]);
    done(side)
}

pub fn going_to_the_far_field_and_back(side: &mut Side) -> Seen {
    side.hold("dirt", 5);
    side.walk(4);
    let left = side.from_origin();
    side.note("出发前离场地", left);
    side.dim("base:far");
    side.note("在哪", side.game.active_dimension().as_str().to_owned());
    side.note("远处背包里的泥土", side.count("dirt"));
    side.dim("base:overworld");
    side.note("回来在哪", side.game.active_dimension().as_str().to_owned());
    side.note("回来离场地", side.from_origin());
    side.see_block("场地还在", [1, -1, 1]);
    done(side)
}
