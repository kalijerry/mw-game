//! 进服回复带着服主的地图限制。

use anyhow::Result;
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, LiveClient, MapRules,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_session::PlayerId;

#[allow(dead_code)]
mod support;
use support::{add_dim_ground, create_dimension_save, DEEP_RECORDS, POS};

const TICKET: [u8; 32] = [7; 32];

#[tokio::test]
async fn the_spawn_reply_carries_the_map_rules() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = create_dimension_save(&dir, &DEEP_RECORDS)?;
    add_dim_ground(&dir, &blocks, "expedition-deep", (0, 0, 0))?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut rules = MapRules::default();
    rules.turn_off("radar,waypoints")?;
    rules.require("base:stone")?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(5), 1, POS)?;
    grants.set_map_rules(rules.clone());
    let auth = AuthorityService::open(AuthorityConfig::new(&dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth);
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    let handle = tokio::spawn(async move {
        let _ = server.run().await;
    });
    let spawn = client.fetch_spawn(Mode::Tcp).await?;
    handle.abort();
    assert_eq!(spawn.map_rules, rules);
    Ok(())
}
