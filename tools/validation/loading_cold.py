"""Compare the same PlusD binary with cold CPU prefetch off/on; private fixture only."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

exe, source, output = map(lambda s: Path(s).resolve(), sys.argv[1:4])
assert exe.is_file() and (source / "ProjectSettings/Project.json").is_file()
output.mkdir(exist_ok=False)
fixture = output / "Fixture"
shutil.copytree(source, fixture)
before = hashlib.sha256(exe.read_bytes()).hexdigest()
base = {k: v for k, v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_STREAM_ASYNC="1", PLUSD_LOADING_AUDIT="1",
            PLUSD_LOADING_WORKERS="2", PLUSD_VK_VALIDATION="1",
            PLUSD_VK_ENTRADA_FIJA="1", PLUSD_VK_ENCUENTRO="relay-qa",
            PLUSD_VK_FRAMES="120", PLUSD_PORTABLE="1")
rows = []
for idx, mode in enumerate("ABBA", 1):
    env = dict(base, PLUSD_LOADING_COLD_PIPELINE=str(int(mode == "B")))
    log = output / f"{idx}-{mode}.log"
    start = time.perf_counter()
    with log.open("wb") as stream:
        job = subprocess.run([str(exe), "--project", str(fixture),
                              "--resolution", "1280x720", "--surface-quality", "high"],
                             env=env, cwd=fixture, stdout=stream,
                             stderr=subprocess.STDOUT, timeout=120)
    elapsed = time.perf_counter() - start
    msg = log.read_text("utf8", errors="replace")
    assert job.returncode == 0 and "120 frames presentados" in msg, msg[-2000:]
    assert not re.search(r"VUID-|SYNC-HAZARD|Validation Error", msg)
    events = [(int(i), h == "true", int(p), int(u), x, z)
              for i, h, p, u, x, z in re.findall(
                  r"C07_STREAM id=(\d+) hit=(true|false) prepare_us=(\d+) upload_us=(\d+) pos_x=([^\s]+) pos_z=([^\s]+)", msg)]
    assert events
    initial = [r for r in events if r[4:] == events[0][4:]]
    budget = re.findall(r"C07_LOADING_BUDGET peak_estimated_bytes=(\d+) limit_bytes=(\d+)", msg)
    assert budget and int(budget[-1][0]) <= int(budget[-1][1])
    assert ("C07_COLD_PIPELINE completed initial residency pass" in msg) == (mode == "B")
    row = dict(mode=mode, initial_ids=[e[0] for e in initial],
               initial_hits=sum(e[1] for e in initial),
               initial_prepare_us=sum(e[2] for e in initial),
               initial_upload_us=sum(e[3] for e in initial),
               later_events=len(events)-len(initial), total_process_s=elapsed,
               staging_peak=int(budget[-1][0]),
               present_count=120, vk_errors=0)
    rows.append(row)
    print(json.dumps(row), flush=True)
    (output / "result.json").write_text(json.dumps({"binary_sha256": before, "runs": rows}, indent=2))
assert all(r["initial_ids"] == rows[0]["initial_ids"] for r in rows)
assert hashlib.sha256(exe.read_bytes()).hexdigest() == before
print("L21 order/bounds passed; performance candidate requires A/B judgment.")
