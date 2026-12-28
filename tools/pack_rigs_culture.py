"""Machine rigs for the laboratory."""

from rig_art import ART, ModelError

ACCLIMATOR = "pearl_acclimator_t3"


def acclimator():
    """Give the art original its default footprint."""
    if not (ART / "machines" / f"{ACCLIMATOR}.bbmodel").is_file():
        raise ModelError(f"缺少机器造型 art/machines/{ACCLIMATOR}.bbmodel")
    return {"size": [1, 1, 1]}


RIGS = {ACCLIMATOR: acclimator}
BLOCKS = {"acclimator_t3": ACCLIMATOR}
CELLS = None  # Keep the laboratory part's existing single-cell block registration.
