//! 野生蜂巢经现有 Use 命令收下：蜂王和雄蜂入包，蜂巢消失。

use crate::rig::*;
use anyhow::Result;

#[tokio::test]
async fn using_a_wild_hive_gives_both_bees_once() -> Result<()> {
    let r = rig(
        Saved {
            hive: true,
            ..Saved::default()
        },
        false,
    )
    .await?;
    r.use_block(TROUGH_AT).await?;
    assert_eq!(r.block((2, 1, 0)).await?, mw_world::AIR);
    let (_, _, count) = r.saved()?;
    assert_eq!((count("bee_queen"), count("bee_drone")), (1, 1));
    assert!(r.use_block(TROUGH_AT).await.is_err() || r.saved()?.2("bee_queen") == 1);
    Ok(())
}
