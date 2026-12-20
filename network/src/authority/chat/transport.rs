//! 票据、开服号、输入序号和游标均在固定前缀中，校验长度后才分配文本空间。
use super::super::{state::SimRequest, AuthorityService, LiveClient};
use super::*;
use crate::{limits::REQUEST_DEADLINE, Mode};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    time::timeout,
};

impl ChatReply {
    fn bytes(self) -> Vec<u8> {
        let mut out = self.next.to_le_bytes().to_vec();
        out.extend(self.cursor.to_le_bytes());
        out.push(match self.status {
            ChatStatus::Ok => 0,
            ChatStatus::Denied => 1,
            ChatStatus::Invalid => 2,
            ChatStatus::Unavailable => 3,
            ChatStatus::Expired => 4,
            ChatStatus::Teleport(_) => 5,
            ChatStatus::Time(_) => 6,
        });
        if let ChatStatus::Time(time) = self.status {
            out.extend(time.to_le_bytes());
        }
        if let ChatStatus::Teleport(feet) = self.status {
            for n in feet {
                out.extend(n.to_le_bytes());
            }
        }
        out.push(self.lines.len() as u8);
        for line in self.lines {
            out.extend(line.player.0.to_le_bytes());
            out.extend((line.text.len() as u16).to_le_bytes());
            out.extend(line.text.as_bytes());
        }
        out
    }
    async fn read(reader: &mut (impl AsyncRead + Unpin)) -> Result<Self> {
        let next = reader.read_u64_le().await?;
        let cursor = reader.read_u64_le().await?;
        let status = match reader.read_u8().await? {
            0 => ChatStatus::Ok,
            1 => ChatStatus::Denied,
            2 => ChatStatus::Invalid,
            3 => ChatStatus::Unavailable,
            4 => ChatStatus::Expired,
            5 => {
                let mut feet = [0.; 3];
                for f in &mut feet {
                    *f = reader.read_f32_le().await?;
                    ensure!(f.is_finite(), "invalid teleport");
                }
                ChatStatus::Teleport(feet)
            }
            6 => {
                let h = reader.read_f32_le().await?;
                ensure!((0. ..24.).contains(&h), "invalid time");
                ChatStatus::Time(h)
            }
            _ => anyhow::bail!("invalid chat status"),
        };
        let n = reader.read_u8().await? as usize;
        ensure!(n <= PAGE && next > 0, "invalid chat header");
        let mut lines = Vec::with_capacity(n);
        for _ in 0..n {
            let player = PlayerId(reader.read_u64_le().await?);
            let text = read_text(reader).await?;
            ensure!(
                player.0 > 0 && !text.is_empty() && !text.chars().any(char::is_control),
                "invalid chat line"
            );
            lines.push(ChatLine { player, text });
        }
        Ok(Self {
            next,
            cursor,
            status,
            lines,
        })
    }
}
async fn read_text(reader: &mut (impl AsyncRead + Unpin)) -> Result<String> {
    let n = reader.read_u16_le().await? as usize;
    ensure!(n <= MAX_TEXT, "chat text too long");
    let mut data = vec![0; n];
    reader.read_exact(&mut data).await?;
    Ok(String::from_utf8(data)?)
}

impl AuthorityService {
    pub(crate) async fn respond_chat(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        self.grants.authorize_any(&ticket).context("chat denied")?;
        let mut instance = [0; 16];
        reader.read_exact(&mut instance).await?;
        ensure!(instance == self.instance, "expired chat instance");
        let seq = reader.read_u64_le().await?;
        let cursor = reader.read_u64_le().await?;
        let text = read_text(reader).await?;
        ensure!(reader.read(&mut [0]).await? == 0, "trailing request data");
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Chat(Query {
            ticket,
            seq,
            cursor,
            text,
            reply,
        }))?;
        Ok(rx.await.context("chat stopped")??.bytes())
    }
}

impl LiveClient {
    /// 轮询使用空行与序号零。提交新行使用上次回复的下一序号，重试保留原号和内容。
    pub async fn chat(
        &self,
        mode: Mode,
        instance: [u8; 16],
        seq: u64,
        cursor: u64,
        text: &str,
    ) -> Result<ChatReply> {
        ensure!(
            text.len() <= MAX_TEXT && (seq == 0) == text.is_empty(),
            "invalid chat input"
        );
        let mut req = CHAT_REQUEST.to_vec();
        req.extend(self.ticket);
        req.extend(instance);
        req.extend(seq.to_le_bytes());
        req.extend(cursor.to_le_bytes());
        req.extend((text.len() as u16).to_le_bytes());
        req.extend(text.as_bytes());
        let (_, mut reader) = self.session.request(mode, &req).await?;
        timeout(REQUEST_DEADLINE, ChatReply::read(&mut reader)).await?
    }
}
