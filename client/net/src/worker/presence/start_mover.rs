//! 从 `presence` 拆出：`start_mover`、`leave_presence`、`poll_presence` 等。

use super::*;

impl Worker {
    /// 起后台上报任务与主动推送监听任务。
    pub(in super::super) fn start_mover(
        &mut self,
        trail: watch::Receiver<Unconfirmed>,
        flush: Option<crate::session_move::FlushRx>,
    ) {
        self.presence.trail = Some(trail.clone());
        let (lease, leases) = watch::channel(Lease::default());
        let (push_live, push_live_rx) = watch::channel(false);
        let (last_ack, last_ack_rx) = watch::channel(None);
        let (done_tx, done) = tokio_mpsc::unbounded_channel();
        let keepalive_task = tokio::spawn(super::super::presence_keepalive::run(
            self.client.clone(),
            self.cfg.mode,
            leases.clone(),
            self.presence.stamps.clone(),
            done_tx.clone(),
        ));
        let sender = Sender {
            client: self.client.clone(),
            mode: self.cfg.mode,
            trail,
            dig: self.presence.dig.clone(),
            lease: leases.clone(),
            push_live: push_live_rx,
            last_ack,
            stamps: self.presence.stamps.clone(),
            events: self.event_tx.clone(),
            done: done_tx,
            flush,
        };
        let listener = PushListener {
            client: self.client.clone(),
            mode: self.cfg.mode,
            lease: leases,
            last_ack: last_ack_rx,
            live: push_live,
            events: self.event_tx.clone(),
        };
        self.presence.mover = Some(Mover {
            lease,
            done,
            task: tokio::spawn(sender.run()),
            keepalive_task,
            push_task: tokio::spawn(listener.run()),
        });
    }

    pub(in super::super) async fn leave_presence(&mut self) {
        self.presence.rejoin = false;
        let lease = std::mem::take(&mut self.presence.lease);
        self.presence.tell_mover(false);
        if lease != 0 {
            let leave = PlayerMove {
                lease,
                sequence: 1,
                pose: None,
            };
            let _ = send_point(&self.client, self.cfg.mode, leave, &self.presence.stamps).await;
        }
    }

    /// 需要时领租约，再处理后台任务的结果。
    pub(in super::super) async fn poll_presence(&mut self) {
        // 传送清空了碰撞基线。主线程接收新位置前的旧路不能把玩家推回去，
        // 等待脚下区块时暂停上报并保留租约，真正断线或过期才离场。
        let Some(trail) = self.presence.unconfirmed().filter(|_| self.connected) else {
            if self.connected && self.presence.rejoin && self.join_presence().await {
                self.presence.tell_mover(self.connected);
            }
            self.finish_moves().await;
            return;
        };
        if self.presence.lease == 0 && !self.join_presence().await {
            return;
        }
        self.presence.tell_mover(self.connected);
        if self.presence.mover.is_none() {
            match send_trail(
                &self.client,
                self.cfg.mode,
                self.presence.lease,
                &trail,
                &self.presence.stamps,
                None,
            )
            .await
            {
                Ok((_, reply, out_meta)) => {
                    self.presence.stamps.observe(out_meta.as_ref());
                    let feet = publish(&self.event_tx, reply);
                    self.update_server_chunk_center(feet);
                }
                Err(e) if passing(&e) => {}
                Err(e) => self.move_failed(e).await,
            }
        }
        self.finish_moves().await;
    }

    pub(super) async fn finish_moves(&mut self) {
        while let Some(Ok(done)) = self.presence.mover.as_mut().map(|m| m.done.try_recv()) {
            let now = Lease {
                id: self.presence.lease,
                serial: self.presence.spawn_serial,
            };
            if !self.connected || done.lease != now {
                continue;
            }
            match done.result {
                Ok(feet) => self.update_server_chunk_center(feet),
                Err(e) => self.move_failed(e).await,
            }
        }
    }

    pub(super) async fn move_failed(&mut self, e: anyhow::Error) {
        // 玩家已换维度：位姿没有生效，回复也已丢弃。取回新作用域后按新落点重新上报。
        if self.recover_dimension(RequestError::of(&e)).await {
            return;
        }
        if RequestError::of(&e) == Some(RequestError::Rejected) {
            self.presence.rejoin = self.presence.lease != 0;
            self.presence.lease = 0;
        }
        self.enter_reconnect(e.to_string());
    }
}
