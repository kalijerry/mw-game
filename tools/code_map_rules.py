"""代码地图的领域划分。按包名归类：去掉 `mw-`、`mw-mod-` 后先认整名，再认第一段。

新包不要改这里（几条线同时加词会撞在同一行），在自己的 Cargo.toml 里声明：

    [package.metadata.code-map]
    domain = "工业与机器"
"""

DOMAINS = {
    "入口与宿主": "desktop android headless simulator agent autoplay local factory-host pack-host packs runtime actions play local-host",
    "联机": "net network transport session journal relay relayd portmap wire accounts claims gates optrace net-glue player-db player-store",
    "世界与生成": "world worldgen coord mainline ruins sites expedition hamlet village oredist survey map maptile terrain environment worldext fluidfield blocks chronicle zone",
    "存档": "save migrate container settle",
    "画面": "graphics metal scene stream horizon radiance landmark blastfx space-mesh lab",
    "界面与输入": "ui uipaint hudlayout keymap chat audio audio-out camera cheats inspector",
    "玩家、生物与战斗": "player vitals diet combat behavior individual actors creatures fauna armor gear weapon-training wear enchant voyage waypoints omni",
    "物品、建造与内容": "items content sandbox payload construct sculpt casting economy quest board research drops containers showcase trials wiki structure enclosure",
    "工业与机器": "factory core machine machine-ui industry plant plant-hall plant-line plant-parts thermal reactor powerplant rack rack-site datacenter launch works high-bay highbay mod-tether seaport sea-lane cold mod-cold endgame endgame-grid endgame-site yield beam quantum optics antimatter instrument millrace decay",
    "电力": "power power-opt gridstore storage",
    "物流、库网与自动化": "logistics vault vault-host vault-site pathfind signal circuit controller program script filter steward automation command crew bridge",
    "农牧与魔法": "crops farm husbandry genome culture magic rites",
    "物理与载具": "physics motion ring space space-fall space-walk space-store vehicle vehicle-plan fleet forge-ring passengers voxel blast tether",
    "性能与诊断": "bench telemetry trace trace-model crashdump sampler stack symbols symbolize mcp playtest rehearsal rehearsal-web seed-preview",
    "网页控制台": "console",
}
# 单独追加的词（少和别的包撞同一行）。
DOMAINS["物品、建造与内容"] += " life-support"
DOMAINS["工业与机器"] += " extraction"
DOMAINS["电力"] += " river"
