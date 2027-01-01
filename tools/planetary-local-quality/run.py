"""Reproducible, sequential corpus runner. Never writes to source videos."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time

CASES = {"JUP": "jupiter-robin-1200.ser", "SAT": "corpus/saturn-borodog-1200.ser", "MARS": "corpus/mars-borodog-1200.ser"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("p0", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cases", nargs="+", default=list(CASES))
    parser.add_argument("--percent", type=int, default=25)
    parser.add_argument("--step", type=int, default=32)
    parser.add_argument("--radius", type=int, default=20)
    parser.add_argument("--extra", help="second mesh spacing:radius, e.g. 64:40")
    parser.add_argument("--auto", action="store_true", help="choose window sizes and positions from the reference")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    for case in args.cases:
        source = args.p0 / CASES[case]
        before = hashlib.file_digest(source.open("rb"), "sha256").hexdigest()
        start = time.monotonic()
        output = args.output / case
        output.mkdir(parents=True, exist_ok=True)
        with (output / "run.log").open("w") as log:
            command = [str(args.binary.resolve()), str(source.resolve()), str(output.resolve()),
                       str(args.percent), str(args.step), str(args.radius)]
            if args.auto:
                command.append("auto")
            elif args.extra:
                command.append(args.extra)
            subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True)
        after = hashlib.file_digest(source.open("rb"), "sha256").hexdigest()
        assert before == after, "Source unexpectedly changed"
        (output / "source.json").write_text(json.dumps({"path": str(source.resolve()), "sha256": before,
            "unchanged_after_run": True, "elapsed_seconds": time.monotonic() - start}, indent=2))
        print(case, "completed", flush=True)
