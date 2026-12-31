"""L08.2 verifies v1 compatibility and bounded proposed payload waves, no GPU/audio."""
import json
import subprocess
import sys
import time
from pathlib import Path
root,exe,out=(Path(p).resolve() for p in sys.argv[1:4])
projects=[(label,Path(path).resolve()) for label,path in (v.split("=",1) for v in sys.argv[4:])]
out.mkdir(exist_ok=False)
summary={}
formats=set()
expanded=[]
for label,project in projects:
    def run(flag):
        start=time.perf_counter()
        proc=subprocess.run([str(exe),flag,str(project)],cwd=root,capture_output=True,text=True,encoding="utf8",errors="replace",timeout=30,check=True)
        return json.loads(proc.stdout),(time.perf_counter()-start)*1000
    old,_=run("--plan-assets")
    new,ms=run("--plan-asset-costs")
    assert old["schema"]=="plusd.loader.metadata.v1" and new["schema"]=="plusd.loader.metadata.v2"
    assert all(old[k]==new[k] for k in old if k!="schema")
    assert not new["runtime_streaming"]
    p=new["payload_plan"]; by_id={n["id"]:n for n in new["nodes"]}
    cost={c["id"]:c for c in p["costs"]}
    assert set(by_id)==set(cost)
    seen=set();blocked={b["id"]:b["reason"] for b in p["blocked"]}
    for wave in p["waves"]:
        assert 0<len(wave)<=p["limits"]["jobs"]
        source=cpu=gpu=0
        for i in wave:
            c=cost[i];n=by_id[i]
            assert i not in seen and i not in blocked and set(n["requires"])<=seen
            assert "error" not in c and c["scope"]!="LowerBound" and c["gpu_payload_bytes"] is not None
            source+=c["source_bytes"];cpu+=max(c["cpu_payload_bytes"],c["candidate_cpu_reservation"] or 0);gpu+=c["gpu_payload_bytes"]
        assert source<=p["limits"]["source_bytes"] and cpu<=p["limits"]["cpu_bytes"] and gpu<=p["limits"]["gpu_bytes"]
        seen.update(wave)
    assert seen|set(blocked)==set(by_id)
    for i,c in cost.items():
        n=by_id[i]
        assert c["source_bytes"]==n["source_bytes"] and not c["runtime_admission"]
        if n["kind"]!="Bundle":
            assert (project/n["key"]).stat().st_size==c["source_bytes"]
        if "format" in c:
            formats.add(c["format"])
            if c["format"]=="Vzr1":
                assert c["scope"]=="LowerBound" and i in blocked
                expanded.append((label,n["key"],c["source_bytes"],c["cpu_payload_bytes"]))
    s={"nodes":len(by_id),"source_bytes":new["source_bytes"],"cpu_payload_lower_bound":p["known_cpu_payload_or_lower_bound_bytes"],"gpu_payload_known":p["known_gpu_payload_bytes"],
       "payload_waves":len(p["waves"]),"blocked":len(blocked),"unknown":p["unknown_costs"],"formats":sorted({c["format"] for c in cost.values() if "format" in c}),"wall_ms":round(ms,2)}
    print(label,json.dumps(s),flush=True)
    summary[label]=s
    (out/f"{label}.json").write_text(json.dumps(new,indent=2))
assert {"Ash1","Pcm16","Vzr1","ActorWords"}<=formats,formats
assert any(cpu>source*10 for _,_,source,cpu in expanded),expanded
(out/"summary.json").write_text(json.dumps({"projects":summary,"formats":sorted(formats),"expanded_vzr_lower_bounds":expanded},indent=2))
print(json.dumps({"expanded_vzr_lower_bounds":expanded},indent=2),flush=True)
