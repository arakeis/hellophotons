"""Chronométrer les trois acquisitions P0 sur Mac, hors compilation et interface."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess

root = Path(__file__).resolve().parents[2]
diag = root / "target/diagnostics"
cases = {"JUP": "jupiter-robin-1200.ser", "SAT": "corpus/saturn-borodog-1200.ser",
         "MARS": "corpus/mars-borodog-1200.ser"}


def measure(probe, path):
    proc = subprocess.run(["/usr/bin/time", "-l", probe, path], check=True, text=True, capture_output=True)
    data = json.loads(proc.stdout)
    data["peakBytes"] = int(re.search(r"(\d+)\s+maximum resident set size", proc.stderr)[1])
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--reference", type=Path)
    args = parser.parse_args()
    probe = root / "target/release/examples/qualify_ser"
    baseline = json.loads(args.reference.read_text())["cases"] if args.reference else {}
    report = {"macOS": platform.mac_ver()[0], "arch": platform.machine(), "cases": {}}
    for key, name in cases.items():
        path = diag / "planetary-p0" / name
        with path.open("rb") as f:
            sha = hashlib.file_digest(f, "sha256").hexdigest()
        data = measure(probe, path)
        data["sourceSha256"] = sha
        assert data["frames"] == 1200 and len(data["trials"]) == 6
        if args.reference:
            for field in ("sourceSha256", "previewSha256", "stackSha256", "trials", "usable", "kept"):
                assert data[field] == baseline[key][field], (key, field)
        report["cases"][key] = data
        print(key, *(round(data[k+"Seconds"], 3) for k in ("analysis", "comparison", "stack")),
              round(data["peakBytes"]/2**20, 1), "Mio", flush=True)
    args.output.parent.mkdir(exist_ok=True, parents=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
