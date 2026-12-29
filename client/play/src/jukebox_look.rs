//! 唱片机的准星悬停提示：显示“正在播放 / 下一首曲目”及比较器信号强度。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use mw_mod_containers::jukebox::{disc_by_track, JUKEBOX_BLOCK};
use mw_world::{BlockPos, BlockRegistry};

fn track_label(game: &VoxelGame, track: u8) -> Option<String> {
    let spec = disc_by_track(track)?;
    let items = &game.dim.simulation.state().base.items;
    if let Some(id) = items.id(spec.key) {
        return Some(crate::i18n::item_def_name(items.get(id)));
    }
    Some(crate::i18n::tr(&format!("item.{}", spec.key)))
}

impl VoxelGame {
    /// 准星对着唱片机时显示的播放与下一首提示行；不是唱片机时返回空。
    pub(crate) fn jukebox_lines(&self, pos: BlockPos) -> Vec<LookLine> {
        let Some(block) = self.block(pos) else {
            return Vec::new();
        };
        if self
            .registry()
            .def(block)
            .is_none_or(|d| d.name != JUKEBOX_BLOCK)
        {
            return Vec::new();
        }
        let view = self.active_jukeboxes().into_iter().find(|j| j.pos == pos);
        let Some(view) = view else {
            return vec![LookLine::brief(crate::i18n::tr("play.look.jukebox.idle"))];
        };
        let mut lines = Vec::new();
        if view.playing && view.track > 0 {
            let label = track_label(self, view.track).unwrap_or_else(|| format!("#{}", view.track));
            let sig = view.track.to_string();
            lines.push(LookLine::brief(crate::i18n::tr_args(
                "play.look.jukebox.playing",
                &[("track", &label), ("signal", &sig)],
            )));
        } else {
            lines.push(LookLine::brief(crate::i18n::tr("play.look.jukebox.idle")));
        }
        if view.next > 0 {
            let next_label =
                track_label(self, view.next).unwrap_or_else(|| format!("#{}", view.next));
            lines.push(LookLine::brief(crate::i18n::tr_args(
                "play.look.jukebox.next",
                &[("track", &next_label)],
            )));
        } else {
            lines.push(LookLine::brief(crate::i18n::tr(
                "play.look.jukebox.next_none",
            )));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::PackConfig;
    use glam::Vec3;
    use mw_scene::voxel::models::Models;
    use mw_stream::StreamConfig;
    use mw_world::spectacle::{Spectacle, SpectacleKind};
    use mw_world::{Chunk, ChunkPos, ChunkSource, LocalPos};
    use std::sync::Arc;

    struct Pending;
    impl ChunkSource for Pending {
        fn generate(&self, _: ChunkPos) -> Chunk {
            unreachable!()
        }
        fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
            None
        }
        fn deferred(&self) -> bool {
            true
        }
    }

    #[test]
    fn hover_tooltip_shows_now_playing_and_next_track() {
        let mut game = VoxelGame::open_remote(
            &Models::default(),
            Arc::new(Pending),
            Vec3::ZERO,
            StreamConfig {
                threads: 1,
                radius_h: 1,
                radius_v: 1,
                ..Default::default()
            },
            PackConfig::default(),
        )
        .unwrap();
        let jb = game.registry().lookup(JUKEBOX_BLOCK).unwrap();
        let at = BlockPos::new(2, 4, 3);
        let mut chunk = Chunk::filled(mw_world::AIR);
        chunk.set(LocalPos::new(2, 4, 3), jb);
        game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
        game.set_remote_spectacles(
            ChunkPos::new(0, 0, 0),
            vec![Spectacle {
                kind: SpectacleKind::Jukebox {
                    track: 1,
                    next: 15,
                    playing: true,
                    start_ms: 0,
                },
                at,
                radius: 48,
                permille: 1000,
            }],
        );
        let lines = game.jukebox_lines(at);
        assert_eq!(lines.len(), 2);
        assert!(
            lines[0].text.contains("暖炉余烬") || lines[0].text.contains("Hearth Ember"),
            "unexpected line 0: {}",
            lines[0].text
        );
        assert!(lines[0].text.contains("1"));
        assert!(
            lines[1].text.contains("星冕终章") || lines[1].text.contains("Crown Finale"),
            "unexpected line 1: {}",
            lines[1].text
        );
    }

    #[test]
    fn music_now_ms_uses_remote_clock_when_connected() {
        let mut game = VoxelGame::open_remote(
            &Models::default(),
            Arc::new(Pending),
            Vec3::ZERO,
            StreamConfig {
                threads: 1,
                radius_h: 1,
                radius_v: 1,
                ..Default::default()
            },
            PackConfig::default(),
        )
        .unwrap();
        game.apply_remote_decks(&crate::RemoteDecks {
            now_ms: 12_345,
            received: std::time::Instant::now(),
            rings: Vec::new(),
            forges: Vec::new(),
            towers: Vec::new(),
        })
        .unwrap();
        assert_eq!(game.global_time_ms(), 0);
        assert!(
            game.music_now_ms() >= 12_345,
            "music_now_ms should follow remote clock, got {}",
            game.music_now_ms()
        );
    }
}
