"""Validate real sector transitions from bounded Loader/pacing logs."""
import argparse
import hashlib
import json
from pathlib import Path
import re

EVENT = re.compile(r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=(\d+) upload_us=(\d+) pos_x=(\S+) pos_z=(\S+)(?: frame=(\d+) phase=(initial|travel))?")
PACING = re.compile(r"PlusD pacing: warmup=(\d+) samples=(\d+) fps=([\d.]+) p50_ms=([\d.]+) p95_ms=([\d.]+) p99_ms=([\d.]+) max_ms=([\d.]+) over_60hz=(\d+)")
def summarize(path, legacy):
    raw = path.read_bytes()
    text = raw.decode("utf-8", errors="replace")
    if re.search(r"VUID-|SYNC-HAZARD|Validation Error", text):
        raise ValueError(f"{path}: Vulkan validation")
    match = PACING.search(text)
    presented = re.search(r"plusd-vulkan: (\d+) frames presentados", text)
    if not match or not presented:
        raise ValueError(f"{path}: missing pacing/presentation")
    warmup, samples, fps, p50, p95, p99, worst, late = match.groups()
    if int(presented[1]) != int(samples) + int(warmup) + 1:
        raise ValueError(f"{path}: incomplete samples")
    found = EVENT.findall(text)
    if not found:
        raise ValueError(f"{path}: no loads")
    tags = all(e[6] and e[7] for e in found)
    if not tags and (not legacy or any(e[6] or e[7] for e in found)):
        raise ValueError(f"{path}: missing or mixed frame tags")
    initial_pos = found[0][4:6]
    groups = {"initial": [], "travel": []}
    for i, hit, prep, upload, x, z, frame, phase in found:
        if tags:
            if phase != ("initial" if int(frame) == 0 else "travel"):
                raise ValueError(f"{path}: contradictory phase")
        else:
            phase = "initial" if (x,z) == initial_pos else "travel"
        groups[phase].append(dict(id=int(i), hit=hit=="true", prep_us=int(prep),
                                  upload_us=int(upload), pos=[float(x),float(z)],
                                  frame=int(frame) if tags else None))
    if not groups["travel"] or len({tuple(e["pos"]) for e in groups["travel"]}) < 2:
        raise ValueError(f"{path}: no demonstrated travel")
    if tags and any(a["frame"] > b["frame"] for a,b in zip(groups["travel"], groups["travel"][1:])):
        raise ValueError(f"{path}: frame order invalid")
    releases = text.count("C07_RELEASE id=") if tags else len(re.findall(r"Paseo[^\r\n]*descargar ", text))
    if releases == 0:
        raise ValueError(f"{path}: no demonstrated retire requests")
    return dict(log=path.name, sha256=hashlib.sha256(raw).hexdigest(), tagged=tags,
                frames=int(presented[1]), warmup=int(warmup), samples=int(samples),
                fps=float(fps), p50_ms=float(p50),p95_ms=float(p95),p99_ms=float(p99),
                max_ms=float(worst),late60=int(late),
                releases=releases,
                gpu_activates=text.count("C07_GPU_ACTIVATE"),
                initial=groups["initial"], travel=groups["travel"],
                travel_hits=sum(e["hit"] for e in groups["travel"]),
                travel_upload_us=sum(e["upload_us"] for e in groups["travel"]))
if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("logs", type=Path, nargs="+")
    p.add_argument("--legacy", action="store_true", help="Explicitly accept old position-only logs")
    args=p.parse_args()
    rows=[summarize(q,args.legacy) for q in args.logs]
    signature=lambda r: [(e["id"],e["pos"]) for e in r["initial"]+r["travel"]]
    # Old runs may differ in float rounding at reentry; demand same ID order,
    # do not silently declare exact positional/pixel equivalence.
    if any([e[0] for e in signature(r)] != [e[0] for e in signature(rows[0])] for r in rows):
        raise ValueError("different activation order")
    print(json.dumps({"runs":rows,"same_id_order": True},indent=2))
