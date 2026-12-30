//! 用本地宿主开单人世界：本进程里开一个权威服务，画面这边和联机走同一条路。
//!
//! 两种单机的存档不通用：旧单机建的世界打不开（文件原样留着）；交给过本地宿主的世界一直由它打开，
//! 因为两边各存一份玩家数据，轮流打开会对不上。没有可写的存档目录时开不了单人世界。

mod lan;
pub(super) use lan::LanState;

use super::Play;
use mw_local_host::{Backup, LocalHost, Problem};
use mw_net::{NetSession, RemoteChunkSource};
use mw_play::VoxelGame;
use mw_telemetry::Level;
use mw_ui::i18n::tr_args;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// 退出备份保留几份，和旧单机一样。
const KEEP: usize = 5;

/// 一个已经开好的本地世界。先断会话，再收宿主。
pub(super) struct Hosted {
    pub(super) session: NetSession,
    pub(super) host: LocalHost,
}

/// 这个存档该怎么开。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Route {
    /// 服务端建好新世界，直接归本地宿主。
    Create(PathBuf),
    /// 直接用本地宿主开。
    Hosted(PathBuf),
    /// 旧单机的世界，本地宿主不打开。
    Old,
}

pub(super) fn route(dir: &Path) -> Route {
    if mw_local_host::is_hosted(dir) {
        Route::Hosted(dir.to_owned())
    } else if dir.join("world.txt").exists() {
        Route::Old
    } else {
        Route::Create(dir.to_owned())
    }
}

/// [`route`]，另外拒绝没有可写目录的情况：单人世界离不开存档目录。
pub(super) fn plan(world: Option<&Path>) -> Result<Route, String> {
    world
        .map(route)
        .ok_or_else(|| tr_args("desk.host.no_dir", &[]))
}

/// 按新建页的选择建一个归本地宿主的世界。没有选择时用默认的玩法包和预设。
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn create(
    dir: &Path,
    seed: i64,
    profile: mw_play::WorldProfile,
    creative: bool,
    packs: Option<mw_ui::PackSelection>,
    edition: mw_play::Edition,
    preset: Option<&str>,
) -> Result<(), String> {
    create_with_options(
        dir,
        seed,
        profile,
        creative,
        packs,
        edition,
        (preset, None, None),
    )
}

/// 同 [`create`]，并附加规则、模式、难度、极限硬核、奖励箱与世界预设选项。
pub(super) fn create_with_options(
    dir: &Path,
    seed: i64,
    profile: mw_play::WorldProfile,
    creative: bool,
    packs: Option<mw_ui::PackSelection>,
    edition: mw_play::Edition,
    (preset, gamerules, world_options): (
        Option<&str>,
        Option<&mw_ui::GameruleSelection>,
        Option<&mw_ui::WorldOptionsSelection>,
    ),
) -> Result<(), String> {
    let mut config = packs.map_or_else(mw_play::PackConfig::default, |p| {
        mw_play::PackConfig::from_flags(p.factory, p.vault, p.farm, p.husbandry, p.combat)
    });
    // 本端没编进来的玩法不开，开了自己装配不了。
    config.enable_factory &= cfg!(feature = "factory");
    config.enable_vault &= cfg!(feature = "vault");
    config.enable_farm &= cfg!(feature = "farm");
    config.enable_husbandry &= cfg!(feature = "husbandry");
    config.enable_combat &= cfg!(feature = "combat");
    config.edition = edition;
    let ids = mw_play::resolve_pack_plan(&config)?
        .ordered
        .iter()
        // 版本单独交给服务端，不算可选的玩法包。
        .filter(|m| mw_play::Edition::of_packs([m.id]) == mw_play::Edition::Full)
        .map(|m| m.id.to_owned())
        .collect();
    let mut spec = mw_local_host::NewWorldSpec {
        profile,
        creative,
        edition,
        packs: Some(ids),
        ..mw_local_host::NewWorldSpec::new(seed)
    };
    if let Some(rules) = gamerules.filter(|g| !g.is_default()) {
        spec = spec.with_gamerules_text(&rules.encode_text())?;
    }
    if let Some(opts) = world_options.filter(|o| !o.is_default()) {
        spec = spec.with_world_options_text(&opts.encode_text())?;
        if preset.is_none() || preset == Some(mw_play::FLAT_PRESET) {
            if let Some(parsed) = &spec.world_options {
                spec.preset = parsed.preset_string();
            }
        }
    }
    if let Some(preset) = preset {
        if spec.preset == "standard" {
            spec.preset = preset.to_owned();
        }
    }
    mw_local_host::create(dir, &spec)
}

/// 现搭好的试玩场景交给本地宿主：进场要用指令给物品、改天气，所以房主开着作弊。
pub(super) fn hand_over_trial(dir: &Path) -> Result<(), String> {
    mw_local_host::mark_hosted(dir)?;
    mw_local_host::save_cheats(dir, true).map_err(|e| e.to_string())
}

/// 画面这边的世界、宿主和会话，以及要告诉玩家的话。
pub(super) type Opened = (VoxelGame, Hosted, Vec<String>);

/// 按 `route` 打开本地宿主的世界。
pub(super) fn open_existing(
    route: &Route,
    models: &mw_scene::voxel::models::Models,
    view: &mw_stream::StreamConfig,
    budget: mw_play::ThreadBudget,
) -> Result<Opened, String> {
    match route {
        Route::Hosted(dir) | Route::Create(dir) => open(dir.clone(), models, view.clone(), budget),
        Route::Old => Err(mw_ui::i18n::tr("desk.host.old_world")),
    }
}

/// 以区块计的半径，超过服务端上限的由服务端收。
fn chunks(radius: i32) -> u8 {
    u8::try_from(radius.max(1)).unwrap_or(u8::MAX)
}

/// 开服并让本机玩家连上，返回画面这边的世界。
pub(super) fn open(
    dir: PathBuf,
    models: &mw_scene::voxel::models::Models,
    view: mw_stream::StreamConfig,
    budget: mw_play::ThreadBudget,
) -> Result<Opened, String> {
    let mut config = crate::headless_host::host_config(dir)?;
    config.range.view = [view.radius_h, view.radius_v].map(chunks);
    let host = LocalHost::open(config)?;
    let packs = mw_play::pack_config_from_requirements(host.requirements())?;
    let (source, wanted) = RemoteChunkSource::pair();
    let game = VoxelGame::open_remote_with_budget(
        models,
        source.clone(),
        glam::Vec3::ZERO,
        view,
        packs,
        budget,
    )?;
    let session =
        NetSession::connect_local(host.owner_config(), game.registry_arc(), source, wanted);
    let dormant = |pack: &String| tr_args("desk.save.dormant_pack", &[("pack", pack)]);
    let notes = host.dormant_packs().iter().map(dormant).collect();
    Ok((game, Hosted { session, host }, notes))
}

impl Play {
    /// 接上已经开好的本地世界。
    pub(super) fn attach(&mut self, hosted: Hosted) {
        self.net = Some(hosted.session);
        self.host = Some(hosted.host);
        self.vui.set_hosted(true);
        self.last_loaded_sync = Instant::now() - super::remote::LOADED_SYNC_INTERVAL;
        self.apply_settings();
    }

    /// 把想要的视距和设置里的模拟距离告诉本地宿主，视距超过它的上限时提醒一次。不是本地宿主的世界什么也不做。
    pub(super) fn sync_host_range(&mut self, radius: i32) {
        let (Some(host), Some(session)) = (&mut self.host, &self.net) else {
            return;
        };
        let sim = self.vui.ui.ui.settings.simulation_distance;
        let range = mw_local_host::Range {
            view: [radius, self.game.vertical_view()].map(chunks),
            sim: chunks(sim as i32),
        };
        let Some([open, _]) = host.set_range(session, range) else {
            return;
        };
        if radius > i32::from(open) {
            let msg = tr_args("desk.host.view_limited", &[("n", &open.to_string())]);
            self.push_notice(msg);
        }
    }

    /// 每帧：跟着暂停菜单停走，把自动存档和推进的问题告诉玩家。
    pub(super) fn tend_host(&mut self) {
        self.tend_lan();
        let (Some(host), Some(session)) = (&self.host, &self.net) else {
            return;
        };
        let paused = self.vui.ui.paused();
        if host.is_paused() != paused {
            host.set_paused(session, paused);
        }
        let problems = host.take_problems();
        self.tell_problems(problems);
        let failed = self.overlay.save_in_turn();
        self.tell_map(failed);
    }

    /// 手机切到后台：停住世界。回来后由 [`Self::tend_host`] 按菜单状态恢复。
    pub(super) fn halt_host(&mut self) {
        if let (Some(host), Some(session)) = (&self.host, &self.net) {
            host.set_paused(session, true);
        }
    }

    /// 保存本地宿主的世界和界面地图，按需等待写盘。其他世界返回 `false`。
    pub(super) fn save_host(&mut self, wait: bool) -> bool {
        let Some(host) = &self.host else {
            return false;
        };
        let result = if wait {
            host.save()
        } else {
            host.request_save()
        };
        self.tell_problems(result.err().into_iter().collect());
        let failed = self.overlay.save(wait);
        self.tell_map(failed);
        true
    }

    /// 存档、备份并关掉本地世界。不是本地宿主的世界返回 `false`。
    pub(super) fn close_host(&mut self) -> bool {
        let Some(host) = self.host.take() else {
            return false;
        };
        // 赶在备份之前写完，备份里也有地图。
        let failed = self.overlay.save(true);
        let stamp = crate::storage::unique_backup_stamp(host.dir(), "b");
        let problems = host.close(self.net.take(), Some(Backup { stamp, keep: KEEP }));
        self.tell_map(failed);
        self.tell_problems(problems);
        true
    }

    fn tell_map(&mut self, failed: Vec<String>) {
        for msg in failed {
            crate::diag::log(Level::Error, "voxel_app", &msg);
            self.push_notice(msg);
        }
    }

    fn tell_problems(&mut self, problems: Vec<Problem>) {
        for problem in problems {
            let (level, msg) = match problem {
                Problem::Save(e) => (Level::Error, tr_args("desk.save.failed", &[("error", &e)])),
                Problem::Stopped(e) => {
                    (Level::Error, tr_args("desk.host.stopped", &[("error", &e)]))
                }
                Problem::Backup(e) => (
                    Level::Warn,
                    tr_args("desk.save.backup_failed", &[("error", &e)]),
                ),
                Problem::Recovered(note) => (Level::Warn, note),
            };
            crate::diag::log(level, "voxel_app", &msg);
            eprintln!("{msg}");
            self.push_notice(msg);
        }
    }
}

#[cfg(test)]
mod tests;
