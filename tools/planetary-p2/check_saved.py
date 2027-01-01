"""Contrôle du dossier natif issu du scénario planetary-balance sur le corpus P0."""
import hashlib
import json
from pathlib import Path
import struct
import sys

import jsonschema


def check(report):
    result = json.loads(report.read_text())
    assert result["passed"], result
    path = Path(result["manifest"])
    doc = json.loads(path.read_text())
    schema = json.loads(Path("docs/planetary-p0/session.schema.json").read_text())
    jsonschema.validate(doc,schema)
    source = doc["source"]
    out = doc["result"]
    with (Path("target/diagnostics/planetary-p0") /
          ("" if "jupiter" in source["name"] else "corpus") / source["name"]).open("rb") as stream:
        if source.get("hashMode") == "sampled-3pct-v1":
            size = int(source["bytes"])
            length = size // 100
            digest = hashlib.sha256(b"ser-sampled-3pct-v1" + size.to_bytes(8, "little"))
            for start in [0, size//2 - length//2, size-length]:
                stream.seek(start)
                left = length
                while left:
                    chunk = stream.read(min(left, 1024*1024))
                    assert chunk
                    digest.update(chunk)
                    left -= len(chunk)
            assert digest.hexdigest() == source["sha256"]
        else:
            assert hashlib.file_digest(stream,"sha256").hexdigest()==source["sha256"]
    for item in (out["raw"],out["coverage"],doc["steps"][-1]["evidence"]):
        with (path.parent/item["name"]).open("rb") as stream:
            assert hashlib.file_digest(stream,"sha256").hexdigest()==item["sha256"]
    proof = json.loads((path.parent/"provenance.json").read_text())
    ranked = proof["analysis"]["ranked"]
    selection = proof["options"]["selection"]
    selected = [m["index"] for m in ranked[:(len(ranked)*selection["percent"]+99)//100]
                if m["index"] not in selection["exclude"]]
    assert proof["reference"]==selected[0]
    assert [c["index"] for c in proof["contributions"]]==sorted(selected)
    assert len(selected)==out["used"]==len(proof["utcTicks"])
    assert any(c["field"]=="filter" and c["value"]=="R" for c in doc["corrections"])
    raw = (path.parent/"stack.fits").read_bytes()
    assert b"BITPIX  =                  -32" in raw[:2880]
    assert b"HPSTACK =                    T" in raw[:2880]
    w,h = out["xywh"][2:]
    coverage = (path.parent/"coverage.u32").read_bytes()
    assert len(coverage)==4*w*h
    assert max(n for n, in struct.iter_unpack("<I",coverage))==len(selected)
    print(source["name"],len(selected),proof["options"],"OK")


if __name__=="__main__":
    for name in sys.argv[1:]:
        check(Path(name))
