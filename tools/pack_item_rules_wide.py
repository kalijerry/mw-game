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

ORBIT_RULES = """\
orb_ring | plaque pearl ring
orb_hub | plaque pearl link
orb_hub_ship | emblem pearl orbit
orb_datum | plaque pearl radar
orb_bus | plaque amber coil
orb_grid | plaque amber plug
orb_grid_ship | emblem amber bolt
orb_voltage | plaque amber bars
orb_stack | plaque water pipe
orb_air | plaque water wind
orb_air_ship | emblem water drop
orb_pressure | plaque water gauge
orb_isolator | plaque violet gear
orb_lab | plaque violet atom
orb_lab_ship | emblem violet flask
orb_blank | plaque violet grid
orb_rack | plaque bronze shelf
orb_battery | plaque bronze battery
orb_power_ship | emblem bronze arrow_in
orb_flask | plaque bronze bucket
orb_ice | plaque teal snow
orb_ice_ship | emblem teal rain
orb_seed | plaque teal seed
orb_crucible | plaque teal heat
orb_crystal_ship | emblem glass crystal
orb_crystal | plaque glass hex
orb_preform | plaque glass rod
orb_spool | plaque glass coil
orb_fiber_ship | emblem copper lines
orb_fiber | plaque copper link
orb_charge | plaque copper ore
orb_ampoule | plaque copper pipe
orb_alloy_ship | emblem glow flame
orb_alloy | plaque glow caster
orb_gauge | plaque glow mirror
orb_reference | plaque glow beam
"""
ORBIT_ITEMS = tuple(line.split(" | ")[0] for line in ORBIT_RULES.splitlines())

WIDE_RULES += ORBIT_RULES
