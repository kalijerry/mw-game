//! 客户端造型分享的后台合并发送与按需快照拉取。
//!
//! 同一发送周期只保留最新选择（撤销直接覆盖旧排队项）；断线或重连时清空待发项，
//! 必须等玩家在新连接上重新确认后才会再次发布。
use super::{SessionEvent, Worker};
use crate::OutfitRef;
use mw_network::{authority::WardrobeReply, RequestError};

#[derive(Default)]
pub(super) struct WardrobeOutbox {
    pending: Option<Option<OutfitRef>>,
    want_snapshot: bool,
    disabled: bool,
}

impl WardrobeOutbox {
    pub(super) fn set(&mut self, look: Option<OutfitRef>) {
        if self.disabled {
            return;
        }
        self.pending = Some(look);
    }

    pub(super) fn request_snapshot(&mut self) {
        if self.disabled {
            return;
        }
        self.want_snapshot = true;
    }

    pub(super) fn reset(&mut self) {
        self.pending = None;
        self.want_snapshot = false;
        self.disabled = false;
    }
}

impl Worker {
    pub(super) async fn flush_wardrobe(&mut self) {
        if !self.connected || !self.presence.joined() || self.wardrobe.disabled {
            return;
        }
        if let Some(look) = self.wardrobe.pending.take() {
            match self.client.set_wardrobe(self.cfg.mode, look.clone()).await {
                Ok((_, WardrobeReply::Disabled)) => {
                    self.wardrobe.disabled = true;
                    self.wardrobe.pending = None;
                    self.wardrobe.want_snapshot = false;
                    return;
                }
                Ok(_) => {}
                Err(e) if RequestError::of(&e) == Some(RequestError::Busy) => {
                    // 仅在没有更新选择（尤其是撤销）覆盖时才重排旧值。
                    if self.wardrobe.pending.is_none() {
                        self.wardrobe.pending = Some(look);
                    }
                }
                Err(_) => {}
            }
        }
        if self.wardrobe.want_snapshot {
            self.wardrobe.want_snapshot = false;
            match self.client.fetch_wardrobe_snapshot(self.cfg.mode).await {
                Ok((_, Some(snap))) => self.emit(SessionEvent::Wardrobe(snap)),
                Ok((_, None)) => {
                    self.wardrobe.disabled = true;
                    self.wardrobe.pending = None;
                }
                Err(_) => {}
            }
        }
    }
}
