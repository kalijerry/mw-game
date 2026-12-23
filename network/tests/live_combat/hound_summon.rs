//! `/summon base:fauna_work_hound` 回归测试：
//! 1. 召唤后立即登记进战斗宿主（无需等待推进拍），喂食与生存攻击都生效；
//! 2. 攻击工作犬会发送与旧单机一致的「倒下」提示，并通过 `MWE1/K` 同步 `down` 状态；
//! 3. 倒下满一分钟后 `down` 状态自动清除。

use super::rig::*;
use anyhow::{Context, Result};
use mw_mod_combat::host::HOUND_KIND;
use mw_network::authority::{AuthorityCommand, PlayerMove, WildActor};
use mw_network::Mode;

async fn fetch_hound(r: &Rig, id: u64) -> Result<WildActor> {
    let mut view = r.view.lock().await;
    r.client
        .fetch_wildlife(Mode::Tcp, &mut view, &chunks())
        .await?;
    let actors = view.view().map(|v| v.actors).unwrap_or_default();
    actors
        .into_iter()
        .find(|a| a.id == id)
        .context("工作犬不在视野中")
}

async fn drain_chat(r: &Rig, since: &mut u64) -> Result<Vec<String>> {
    let (_, batch) = r.client.fetch_chat(Mode::Tcp, *since, 32).await?;
    let mut out = Vec::new();
    for msg in batch.messages {
        *since = (*since).max(msg.seq);
        out.push(msg.text);
    }
    Ok(out)
}

fn packs_with_fat() -> Vec<mw_runtime::PackManifest> {
    let industry = ["machine", "logistics", "structure", "power", "fluidfield"];
    let mut packs: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| industry.contains(&m.id))
        .collect();
    packs.extend([mw_mod_combat::MANIFEST, mw_mod_economy::MANIFEST]);
    packs
}

#[tokio::test]
async fn summoned_hound_can_be_fed_attacked_and_syncs_down_notice_and_state() -> Result<()> {
    let r = rig_packs(None, packs_with_fat()).await?;
    let (_, spawn) = r
        .client
        .update_presence(Mode::Tcp, PlayerMove::default())
        .await?;
    let first = PlayerMove {
        lease: spawn.lease,
        sequence: 1,
        pose: Some(spawn.pose),
    };
    let (_, joined) = r.client.update_presence(Mode::Tcp, first).await?;
    let [px, py, pz] = joined.pose.feet;

    // 召唤后不推进世界拍，直接验证工作犬已登记进战斗宿主。
    let summon = format!("/summon {HOUND_KIND} {} {} {}", px + 1.0, py, pz);
    let (_, reply) = r
        .client
        .submit_server_command(Mode::Tcp, r.next(), &summon)
        .await?;
    let id: u64 = reply
        .message
        .strip_prefix("summoned ")
        .context("summon reply missing id")?
        .parse()?;

    let mut since = 0;
    let initial = fetch_hound(&r, id).await?;
    assert_eq!(initial.kind, HOUND_KIND);
    assert!(!initial.down, "初始状态不应倒地");
    assert_eq!(initial.hurt_seq, 0);

    // 喂错物品（骨头）：不扣并重置，回复提示。
    r.give("bone", 1).await?;
    r.give("fat", 4).await?;
    r.select(0).await?;
    let feed = AuthorityCommand::FeedHound { actor_id: id };
    r.cmd(feed.clone()).await.context("喂骨头应被受理")?;
    let msgs = drain_chat(&r, &mut since).await?;
    assert!(
        msgs.iter().any(|m| m.contains("不肯吃")),
        "应收到拒食提示: {msgs:?}"
    );

    // 切到油脂连喂三次驯服。
    r.select(1).await?;
    for step in 1..=3 {
        r.cmd(feed.clone()).await.context("喂油脂应被受理")?;
        let msgs = drain_chat(&r, &mut since).await?;
        let expect = if step < 3 {
            format!("（{step}/3）")
        } else {
            "认你做主人了".to_owned()
        };
        assert!(
            msgs.iter().any(|m| m.contains(&expect)),
            "第 {step} 次应收到 {expect}: {msgs:?}"
        );
    }
    assert!(r.cmd(feed).await.is_err(), "已驯服后应拒绝再喂");
    let (_, count) = r.saved()?;
    assert_eq!(count("bone"), 1, "喂错不扣骨头");
    assert_eq!(count("fat"), 1, "喂三次扣三份油脂");
    assert!(r.combat()?.view().later.hounds[&id].tamed());

    // 生存左键攻击：工作犬不死、收到倒下提示、hurt_seq 递增且 down == true。
    r.attack(id).await.context("攻击工作犬应成功")?;
    let msgs = drain_chat(&r, &mut since).await?;
    assert!(
        msgs.iter().any(|m| m == "工作犬倒下了，一分钟后恢复"),
        "应收到与旧单机一致的倒下提示: {msgs:?}"
    );
    let downed = fetch_hound(&r, id).await?;
    assert_eq!(downed.hurt_seq, 1, "攻击工作犬应递增 hurt_seq");
    assert!(downed.down, "攻击后客户端应拿到 down == true");

    // 推进 61 秒后恢复站立，down 状态自动清除。
    r.tick(61)?;
    let recovered = fetch_hound(&r, id).await?;
    assert!(!recovered.down, "一分钟后应清除 down 状态");
    Ok(())
}
