"""The wide patterns that close the `pack_item_rules` table: whole families of items.

Same line format as there. These come last, so any narrower name above wins."""

# 焦化与耐火材料：要排在宽泛的砖类规则前面，所以单独给出。
COKE_RULES = """
fireclay | dust bronze
grog | lump amber
green_fireclay_brick | bricks wood
(green_)?silica_brick | bricks pearl
magnesia | dust pearl
magnesia_brick | bricks bronze"""

WIDE_RULES = """\
vehicle_drone|glider | emblem teal fan
vehicle_.*|reef_hopper|station_shuttle|rover_part_chassis|rover_part_cargo_box | cart amber
rover_part_wheel | ring coal
repair_.*|.*_kit|.*kit_.* | crate amber
apiary_module_.* | plaque gold ~bee
(greenhouse|farm)_.* | plaque leaf ~leaf
route_.* | plaque violet ~arrow_right
cover_.*|part_cover_core | plaque teal ~swap
chest_upgrade | plaque wood level_up
.*(upgrade|expander).* | plaque ~amber ~level_up
module_.*|mod_.*|armor_mod_.*|node_.* | plaque violet ~star
link_tab_.*|part_link_tab|area_link|relay_binder|dispatch_tap | plaque teal ~link
.*(shield).* | plaque ~steel shield
.*(antenna|signal).* | plaque teal dish
.*(gauge|gauge_window|meter).* | dial teal gauge
.*(liner|frame|cover|slide|facade|camo|jacket).* | plaque ~steel bars
part_.*|suit_.*|adapter_.* | plaque amber gear
mat_.*|harvest_.*|refined_specialty.* | ingot ~violet
trough | crate wood
pen_fence | emblem wood bars
temp_platform | plate violet
ritual_trigger | plaque violet target
drawer_convert | crate wood
leather|tanned_leather | cloth copper
quicklime|slaked_lime|lime_mortar | dust snow
flint | dust slate
realgar | dust copper
"""
