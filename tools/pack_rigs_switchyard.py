"""Stations of the switchgear and tower works: angle mill, punch, pickling tank, zinc bath and the cabinet benches.
One block is about a metre."""
from pack_rigs_additive import press, recovery, sieve
from pack_rigs_ceramic import kiln

MAKERS = {"angle_mill_t4": press(4, 3, 3, "steel"), "angle_punch_t4": press(3, 4, 3, "gray"),
          "angle_pickler_t4": recovery("copper"), "galvanize_bath_t4": kiln(5, 3, 3, "steel"),
          "breaker_bench_t4": press(3, 3, 3, "white"), "instr_winder_t4": sieve("copper"),
          "relay_bench_t4": press(3, 3, 3, "copper"), "cabinet_bench_t4": press(4, 4, 3, "white"),
          "cabinet_test_t4": recovery("bright")}
RIGS = dict(MAKERS)
BLOCKS = {name: name for name in MAKERS}
CELLS = "shape"
