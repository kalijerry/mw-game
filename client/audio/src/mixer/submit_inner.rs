//! 从 `mixer` 拆出：`submit_inner`、`pick_file`、`emit` 等。

use super::*;

impl Mixer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn submit_inner(
        &mut self,
        sound: Option<Sound>,
        id: String,
        key: String,
        fallback_channel: Channel,
        at: Option<[f64; 3]>,
        cue_volume: f32,
        pitch: f32,
    ) -> Option<Play> {
        let def = self.registry.get(&id);
        let channel = def.map_or(fallback_channel, |d| d.channel);
        let cooldown_ms = def.map_or_else(|| cooldown_ms(&key), |d| d.cooldown_ms);
        let distance = def
            .and_then(|d| d.max_distance)
            .or_else(|| sound.and_then(default_distance));
        let dist_gain = attenuation(at, self.spatial.listener, distance);
        let (space, space_gain) = place_spatial(&self.spatial, channel, at);
        let family = family(&key);
        let same = self.voices.iter().filter(|(_, f)| f == family).count();
        // 同类叠得越多，新加的越轻，连成一片也不会越来越响。
        let duck = 1.0 / (1.0 + same as f32).sqrt();
        let volume = clamp_unit(cue_volume) * self.effective_gain(channel) * dist_gain;
        if volume <= 0.001 {
            return None;
        }
        self.record_recent(&id, channel);
        if self.muted.contains(&id) {
            return None;
        }
        if self
            .last
            .get(&id)
            .is_some_and(|&t| self.now_ms < t + u64::from(cooldown_ms))
            || self.voices.len() >= MAX_VOICES
            || same >= MAX_PER_FAMILY
        {
            return None;
        }
        self.last.insert(id.clone(), self.now_ms);
        self.voices
            .push((self.now_ms + voice_ms(family), family.to_string()));
        self.counter += 1;
        let file = self.pick_file(&id);
        let pitch = if pitch.is_nan() { 1.0 } else { pitch };
        let (volume_jitter, pitch_jitter) = jitter(family, self.counter as u64);
        let volume = volume * space_gain * duck * volume_jitter;
        let pitch = (pitch * pitch_jitter).clamp(0.25, 4.0);
        Some(Play {
            sound,
            id,
            key,
            channel,
            file,
            at,
            volume: volume.min(1.0),
            pitch,
            space,
        })
    }

    /// 在几个变体里随机挑一个，尽量不和上一次重复。
    pub(super) fn pick_file(&mut self, id: &str) -> Option<String> {
        let n = (hash(self.counter as u64) >> 32) as usize;
        let mut file = self.registry.resolve_file(id, &self.table, n)?;
        if self.last_file.get(id) == Some(&file) {
            file = self.registry.resolve_file(id, &self.table, n + 1)?;
        }
        self.last_file.insert(id.to_string(), file.clone());
        Some(file)
    }

    /// 提交内置提示并交给后端。
    pub fn emit(&mut self, cue: Cue, backend: &mut dyn Backend) -> bool {
        match self.submit(cue) {
            Some(p) => {
                backend.play(&p);
                true
            }
            None => false,
        }
    }

    /// 提交命名空间音效并交给后端。
    pub fn emit_id(
        &mut self,
        id: &str,
        channel: Channel,
        at: Option<[f64; 3]>,
        volume: f32,
        pitch: f32,
        backend: &mut dyn Backend,
    ) -> bool {
        match self.submit_id(id, channel, at, volume, pitch) {
            Some(p) => {
                backend.play(&p);
                true
            }
            None => false,
        }
    }
}
