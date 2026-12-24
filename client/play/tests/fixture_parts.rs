//! 摆件、照明和实用方块在工作台做得出来。

#[test]
fn fixtures_are_craftable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    for key in [
        "tool_rack",
        "display_rack",
        "picture_frame",
        "display_frame",
        "map_frame",
        "desk_bell",
        "ceiling_lamp",
        "strip_light",
        "lamp_post",
        "floodlight",
        "grow_lamp",
        "uv_lamp",
        "wireless_lever",
        "fluid_gauge",
        "lift_pad",
        "bounce_pad",
        "glider",
    ] {
        let id = items.ids().find(|&i| items.get(i).key == key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
