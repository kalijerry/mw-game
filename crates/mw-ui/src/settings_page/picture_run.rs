//! 子页动作：打开返回、应用撤销还原、步进和拖动。

use super::picture::{lock_key, Baseline, ItemLock, Knob, Pic};
use super::picture_values::{choices, choose, knob_value, range, reset, set_knob};
use super::SettingsPage;
use crate::settings::picture::sample::{PackInfo, Unavailable};
use crate::settings::Settings;
use crate::ui_audio::UiSound;

impl SettingsPage {
    /// 在子页里按返回：回到画面页并返回 `true`；不在子页返回 `false`。
    pub fn back(&mut self) -> bool {
        let open = self.picture.sub.is_some();
        if open {
            if self.picture.nested {
                self.picture.sub = Some(super::Sub::Cinema);
                self.picture.nested = false;
                self.picture.drag = None;
            } else {
                self.picture.close();
            }
            self.scroll_px = 0.0;
            self.focus = None;
            self.hovered = None;
        }
        open
    }

    /// 填入当前光影包在这台设备上缺的项；这些项禁用，玩家原来的选择保留。
    pub fn set_pack_support(&mut self, pack: &PackInfo) {
        self.picture.lacks = pack
            .unavailable
            .iter()
            .map(|&(i, why)| {
                let lock = match why {
                    Unavailable::PackLacks => ItemLock::PackLacks,
                    Unavailable::DeviceLacks => ItemLock::DeviceLacks,
                    Unavailable::NotReady => ItemLock::NotReady,
                };
                (i, lock)
            })
            .collect();
    }

    /// 触发按钮，或把分段、滑条往后走一步（到头回绕）。返回设置是否变了。
    pub(super) fn run_pic(&mut self, pic: Pic, delta: isize, s: &mut Settings) -> bool {
        if lock_key(&self.picture, pic, s).is_some() {
            self.sounds.push(UiSound::Denied);
            return false;
        }
        let before = s.clone();
        match pic {
            Pic::Open(sub) => {
                self.picture.nested = self.picture.sub == Some(super::Sub::Cinema);
                self.picture.sub = Some(sub);
                self.picture.base.get_or_insert_with(|| Baseline::of(s));
                self.scroll_px = 0.0;
                self.focus = None;
                self.hovered = None;
            }
            Pic::Back => {
                self.back();
            }
            Pic::Tabs => {
                self.picture.section =
                    (self.picture.section as isize + delta).rem_euclid(4) as usize;
                self.scroll_px = 0.;
                self.hovered = None;
            }
            Pic::Compare => {
                let now = Baseline::of(s);
                if let Some(snapshot) = self
                    .picture
                    .comparison
                    .as_ref()
                    .or(self.picture.base.as_ref())
                {
                    snapshot.restore(s);
                }
                self.picture.comparison = Some(now);
            }
            Pic::Apply => {
                self.picture.comparison = self.picture.base.replace(Baseline::of(s));
            }
            Pic::Undo => {
                self.picture.comparison = None;
                if let Some(base) = &self.picture.base {
                    base.restore(s);
                }
            }
            Pic::Reset(group) => reset(group, s),
            Pic::Item(_) | Pic::Knob(_) => {
                if let Some((labels, cur)) = choices(pic, s) {
                    let mut len = labels.len() as isize;
                    // 「自定义」只用来显示，不能选。
                    if pic == Pic::Knob(Knob::Style) {
                        len -= 1;
                    }
                    choose(pic, (cur as isize + delta).rem_euclid(len) as usize, s);
                } else if let Pic::Knob(k) = pic {
                    if let Some((lo, hi, step)) = range(k) {
                        let next = knob_value(k, s) + delta as f32 * step;
                        set_knob(k, if next > hi + step * 0.5 { lo } else { next }, s);
                    }
                }
            }
        }
        if *s != before && !matches!(pic, Pic::Compare) {
            self.picture.comparison = None;
        }
        self.sounds.push(UiSound::Click);
        *s != before
    }

    /// 直接选第 `n` 段。
    pub(super) fn pick_pic(&mut self, pic: Pic, n: usize, s: &mut Settings) -> bool {
        if lock_key(&self.picture, pic, s).is_some() {
            self.sounds.push(UiSound::Denied);
            return false;
        }
        let before = s.clone();
        choose(pic, n, s);
        let changed = *s != before;
        if changed {
            self.picture.comparison = None;
            self.sounds.push(UiSound::Tab);
        }
        changed
    }

    /// 把滑条拖到 0..=1 的位置。返回设置是否变了。
    pub(super) fn slide_knob(&mut self, k: Knob, t: f32, s: &mut Settings) -> bool {
        if lock_key(&self.picture, Pic::Knob(k), s).is_some() {
            return false;
        }
        let Some((lo, hi, _)) = range(k) else {
            return false;
        };
        let before = s.clone();
        set_knob(k, lo + t.clamp(0.0, 1.0) * (hi - lo), s);
        let changed = *s != before;
        if changed {
            self.picture.comparison = None;
            self.sounds.push(UiSound::Tick);
        }
        changed
    }
}
