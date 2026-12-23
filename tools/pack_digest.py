"""Canonical file digests for resource pack reproducibility checks.

PNG files hash their mode, size, and decoded pixel bytes so zlib vs zlib-ng
differences across platforms do not cause false mismatches. All other files
hash raw bytes.
"""
import hashlib
from pathlib import Path

import PIL
from PIL import Image

EXPECTED_PILLOW = "13.0.0"


def pillow_hint(version=None):
    """Return a diagnostic note when Pillow differs from the CI-pinned version."""
    current = PIL.__version__ if version is None else version
    if current == EXPECTED_PILLOW:
        return ""
    return (
        f"Pillow {current} != {EXPECTED_PILLOW} (CI pack-art.yml "
        f"pins pillow=={EXPECTED_PILLOW}; vector rasterization differs across versions)"
    )


def file_digest(path):
    """Hash decoded PNG pixels (with mode and size) or raw bytes for other files."""
    path = Path(path)
    if path.suffix.lower() == ".png":
        with Image.open(path) as img:
            header = f"PNG:{img.mode}:{img.width}x{img.height}:".encode("ascii")
            return hashlib.sha256(header + img.tobytes()).hexdigest()
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_digest(root, skip_top=()):
    """Map POSIX relative paths under root to canonical file digests."""
    root = Path(root)
    return {
        p.relative_to(root).as_posix(): file_digest(p)
        for p in sorted(root.rglob("*"))
        if p.is_file() and (not skip_top or p.relative_to(root).parts[0] not in skip_top)
    }


def raw_tree_digest(root, skip_top=()):
    """Map POSIX relative paths under root to raw byte SHA-256 digests."""
    root = Path(root)
    return {
        p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(root.rglob("*"))
        if p.is_file() and (not skip_top or p.relative_to(root).parts[0] not in skip_top)
    }
