"""Decode PLUSD_COMPOSE_COVERAGE=18 sRGB PNG; no performance inference."""
import argparse
import json
from pathlib import Path
from PIL import Image

def measure(path):
    totals = [0, 0, 0]
    invalid = 0
    with Image.open(path) as img:
        for r, g, b in img.convert("RGB").get_flattened_data():
            if r % 15 or g % 15 or b % 15 or not 0 <= b <= g <= r <= 240:
                invalid += 1
            for i, value in enumerate((r, g, b)):
                totals[i] += value // 15
    if invalid:
        raise ValueError(f"{path}: {invalid} invalid diagnostic pixels")
    total, geometry, both = totals
    return {"total": total, "same_geometry": geometry,
            "same_geometry_and_hdr": both, "invalid_pixels": invalid,
            "pct_geometry": round(100 * geometry / max(total, 1), 4),
            "pct_both": round(100 * both / max(total, 1), 4)}

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("png", nargs="+", type=Path)
    args = parser.parse_args()
    print(json.dumps({p.stem: measure(p) for p in args.png}, indent=2))
