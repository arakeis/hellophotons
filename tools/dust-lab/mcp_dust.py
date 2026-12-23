#!/usr/bin/env python3
"""Détection seule. L'entrée standard est le fichier déjà ouvert en lecture par hp-mcp."""

import json
import sys

sys.dont_write_bytecode = True


def main():
    import dust
    from image_io import bayer_pattern, read_image

    flags = sys.argv[2:]
    if len(sys.argv) < 2 or sys.argv[1] not in ("fits", "xisf") or set(flags) - {"--diffuse", "--profiles"}:
        return 2
    image, header = read_image("input." + sys.argv[1], source=sys.stdin.buffer)
    pattern = bayer_pattern(image, header)
    diffuse = "--diffuse" in sys.argv
    candidates = dust.inspect_pixels(image, model="v4", diffuse=diffuse, pattern=pattern)["candidates"]
    zones = [
        {
            "id": c["id"],
            "sign": c["sign"],
            "score": c["score"],
            "x": c["x"],
            "y": c["y"],
            "outerRadiusPx": c["radius"],
            "innerRadiusPx": c.get("inner_radius"),
            "axisRatio": c.get("axis_ratio"),
            "angleRad": c.get("angle"),
            "fitted": "axis_ratio" in c,
            **({"haloOffsetPx": c["halo_offset"]} if "halo_offset" in c else {}),
        }
        for c in candidates[:100]
    ]
    report = {
        "model": "v4",
        "width": image.shape[-1],
        "height": image.shape[-2],
        "bayer": pattern,
        "diffuse": diffuse,
        "total": len(candidates),
        "zones": zones,
    }
    if "--profiles" in flags:
        # Données internes au rejeu Rust, jamais envoyées au client MCP.
        fields = ("id", "x", "y", "radius", "inner_radius", "axis_ratio", "angle", "sign",
                  "log_profile", "log_harmonics", "halo_offset")
        report["profiles"] = [{k: c[k] for k in fields if k in c} for c in candidates[:100]]
    print(json.dumps(report, allow_nan=False))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError):
        sys.exit(3)
