"""L08 metadata planner, dependency/budget oracle; fixtures are not gameplay scenes."""
import hashlib,json,shutil,subprocess,sys,time,wave
from pathlib import Path
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);out=Path(sys.argv[3]);out.mkdir(exist_ok=False)
source=root/"No incluye/H5-C06-09/QA-Encuentro-02"
banks={"encounter":source,"s17":root/"No incluye/H5-C06-09/QA-S17-Cine-Accent","zona-cero":root/"projects/Zona Cero"}
fixture=out/"four-types";shutil.copytree(source,fixture)
scene=fixture/"Assets/Sector.scene.json";data=json.loads(scene.read_text(encoding="utf8"))
wav=scene.parent/"test-silence.wav"
with wave.open(str(wav),"wb") as w:
    w.setnchannels(1);w.setsampwidth(2);w.setframerate(48000);w.writeframes(bytes(4800*2))
data["world_life"]={"effects":{"activity":wav.name,"voice":wav.name}}
scene.write_text(json.dumps(data),encoding="utf8")
banks["four-types"]=fixture
def run(path,expect=True):
    start=time.perf_counter()
    proc=subprocess.run([str(exe),"--plan-assets",str(path)],cwd=root,capture_output=True,text=True,encoding="utf8",errors="replace",timeout=20)
    if not expect:assert proc.returncode!=0;return proc.stderr
    assert proc.returncode==0,proc.stderr
    j=json.loads(proc.stdout);j["wall_ms"]=(time.perf_counter()-start)*1000
    return j
def audit(j,path):
    nodes=j["nodes"];ids={n["id"]:n for n in nodes};seen=set()
    assert len({n["key"] for n in nodes})==len(nodes)
    assert j["source_bytes"]==sum((path/n["key"]).stat().st_size for n in nodes if n["kind"]!="Bundle")
    for batch in j["waves"]:
        assert 0<len(batch)<=j["max_jobs"]
        assert sum(ids[i]["source_bytes"] for i in batch)<=j["source_budget_per_wave"]
        assert all(i not in seen and set(ids[i]["requires"])<=seen for i in batch)
        seen.update(batch)
    assert seen|{b["id"] for b in j["blocked"]}==set(ids)
    assert not j["runtime_streaming"]
results={}
for name,bank in banks.items():
    j=run(bank);audit(j,bank);results[name]=j
    (out/f"{name}.json").write_text(json.dumps(j,indent=2))
    print(name,len(j["nodes"]),j["source_bytes"],len(j["waves"]),len(j["blocked"]),round(j["wall_ms"],2),flush=True)
four=results["four-types"]
assert {"Geometry","Texture","Animation","Audio"}<={n["kind"] for n in four["nodes"]}
assert len([n for n in four["nodes"] if n["kind"]=="Audio"])==1
effect=[n for n in four["nodes"] if n["key"]=="bundle:world-life"][0]
assert len(effect["requires"])==1
with wav.open("r+b") as f:f.truncate(40*1024*1024)
oversized=run(fixture);audit(oversized,fixture)
assert {x["reason"] for x in oversized["blocked"]}=={"NeedsChunking","DependencyBlocked"}
(out/"oversized.json").write_text(json.dumps(oversized,indent=2))
data["world_life"]["effects"]["activity"]="../escape.wav";scene.write_text(json.dumps(data))
error=run(fixture,False);assert "invalid relative asset path" in error,error
(out/"summary.json").write_text(json.dumps({"banks":{k:{"nodes":len(v["nodes"]),"bytes":v["source_bytes"],"kinds":sorted({n["kind"] for n in v["nodes"]}),"wall_ms":v["wall_ms"]} for k,v in results.items()},"oversized_blocked":oversized["blocked"],"traversal_rejected":True,"shared_audio_once":True},indent=2))
print("oversized and traversal gates passed",flush=True)