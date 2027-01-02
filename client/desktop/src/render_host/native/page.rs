//! 把本地光影页动作送到宿主。设备更换后由场景交付层补齐快照。
use super::{camera, handle, lighting::Context, Native};
use mw_ui::shader_packs::{EditorUpdate, PackIntent};

impl Native {
    pub(super) fn output(&self) -> [u32; 2] {
        self.lighting
            .as_ref()
            .map_or(self.size, |l| l.output(self.size))
    }

    pub(super) fn packs(&mut self, intent: Option<PackIntent>) -> Option<EditorUpdate> {
        let window = handle(self.window.as_deref()).ok()?;
        let lighting = self.lighting.as_mut()?;
        let mask = camera::mask(self.size, self.eyes);
        let mut ctx = Context::new(&mut self.device, window, self.size, self.flags, &mask);
        let state = lighting.interact(&mut ctx, self.reply.flags, intent);
        if let Some(r) = ctx.reply {
            self.reply = r;
        }
        let rebuilt = ctx.rebuilt;
        if rebuilt {
            if let Err(e) = self.reset_scene() {
                self.problem = Some(e);
            }
        }
        Some(state)
    }
}
