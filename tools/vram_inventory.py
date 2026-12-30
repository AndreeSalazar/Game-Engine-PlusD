"""Analyze PlusD Vulkan memory traces, not OS/driver residency or PCIe traffic."""
import argparse
import csv
import json
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

@dataclass
class Allocation:
    seq: int
    bytes: int
    heap: int
    flags: int
    kinds: set[str] = field(default_factory=set)
    resources: set[tuple[str, str]] = field(default_factory=set)

    @property
    def local(self):
        return bool(self.flags & 1)

    @property
    def kind(self):
        return next(iter(self.kinds)) if len(self.kinds) == 1 else "unbound" if not self.kinds else "mixed"

def analyze(rows):
    live = {}
    retired = []
    peak_local = 0
    peak_all = 0
    snapshot = []
    active_local = 0
    active_all = 0
    heap_live = Counter()
    heap_peak = Counter()
    mapped_bytes = mapped_calls = initialize_bytes = 0
    errors = []
    prev_seq = 0
    for row in rows:
        seq = int(row["seq"])
        if seq != prev_seq + 1:
            errors.append(f"sequence gap at {seq}")
        prev_seq = seq
        key = row["device"], row["memory"]
        event = row["event"]
        if event == "alloc":
            if key in live:
                errors.append(f"duplicate live allocation at {seq}")
                continue
            a = Allocation(seq, int(row["bytes"]), int(row["heap"]), int(row["flags"]))
            live[key] = a
            active_all += a.bytes
            active_local += a.bytes if a.local else 0
            heap_live[a.heap] += a.bytes
            heap_peak[a.heap] = max(heap_peak[a.heap], heap_live[a.heap])
            peak_all = max(peak_all, active_all)
            if active_local > peak_local:
                peak_local = active_local
                snapshot = [x for x in live.values() if x.local]
            continue
        a = live.get(key)
        if a is None:
            errors.append(f"{event} without live allocation at {seq}")
            continue
        if event == "bind":
            a.kinds.add(row["resource_kind"])
            a.resources.add((row["resource_kind"], row["resource"]))
        elif event == "map":
            mapped_calls += 1
            mapped_bytes += int(row["bytes"])
        elif event == "uniform_local_init":
            initialize_bytes += int(row["bytes"])
        elif event == "free":
            live.pop(key)
            retired.append(a)
            active_all -= a.bytes
            active_local -= a.bytes if a.local else 0
            heap_live[a.heap] -= a.bytes
    if errors:
        raise ValueError("; ".join(errors[:10]))
    categories = Counter()
    sizes = Counter()
    for a in snapshot:
        categories[a.kind] += a.bytes
        sizes[(a.kind, a.bytes, a.heap)] += 1
    assert sum(categories.values()) == peak_local
    return {
        "allocations": len(retired)+len(live), "freed": len(retired),
        "live_bytes_end": active_all,
        "peak_local_bytes": peak_local, "peak_all_traced_bytes": peak_all,
        "heap_peak_bytes": dict(sorted(heap_peak.items())),
        "at_local_peak_by_kind_bytes": dict(categories),
        "largest_groups_at_local_peak": [
            {"kind": kind, "allocation_bytes": size, "count": count, "heap": heap,
             "group_bytes": size*count}
            for (kind,size,heap),count in sorted(sizes.items(),
                key=lambda item: item[0][1]*item[1],reverse=True)],
        "mapped_calls": mapped_calls, "mapped_range_bytes": mapped_bytes,
        "uniform_local_init_bytes": initialize_bytes,
        "notes": "Mapped ranges are not PCIe bytes; traced local allocations are not total physical VRAM. Heap peaks may occur at different events."
    }

def read(path):
    with path.open(newline="", encoding="utf-8-sig") as stream:
        return analyze(csv.DictReader(stream))

if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", nargs="+", type=Path)
    args=parser.parse_args()
    print(json.dumps({p.stem: read(p) for p in args.traces}, indent=2))
