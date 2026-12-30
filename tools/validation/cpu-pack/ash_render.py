"""N02 real Vulkan A/B/A, clear scene, fixed route, sorted worker fingerprints."""
import json,os,re,subprocess,sys
from pathlib import Path
from PIL import Image,ImageChops
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);fixture=root/"No incluye/Loading-05/Cohort/QA-Loading-Corridor";out=Path(sys.argv[3]);out.mkdir(exist_ok=False)
base={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
base.update(PLUSD_VK_ENTRADA_FIJA="1",PLUSD_VK_ENCUENTRO="1",PLUSD_MAX_FPS="60",PLUSD_VK_FRAMES="360",PLUSD_LOADING_REPLAY="1",
PLUSD_LOADING_AUDIT="1",PLUSD_STREAM_ASYNC="1",PLUSD_LOADING_GPU_STAGE="1",PLUSD_LOADING_GPU_BURST="1",PLUSD_CPU_PACK="reuse-nasm",PLUSD_ASH_DECODE_HASH="1")
rows=[];images={}
for label,mode in [("A","legacy"),("B","block-nasm"),("A2","legacy")]:
    env=base.copy();env["PLUSD_ASH_DECODE"]=mode;path=out/f"{label}.png";env["PLUSD_VK_CAPTURA_PNG"]=str(path.resolve())
    with (out/f"{label}.log").open("wb") as f:
        subprocess.run([str(exe),"--project",str(fixture),"--resolution","1280x720","--surface-quality","standard"],cwd=root,env=env,stdout=f,stderr=subprocess.STDOUT,check=True,timeout=90)
    t=(out/f"{label}.log").read_text(encoding="utf8",errors="replace")
    hashes=sorted(re.findall(r"C07_ASH_HASH vertices=(\d+) indices=(\d+) ash2=(true|false) hash=([0-9a-f]+)",t))
    positions=re.findall(r"C07_STREAM id=(\d+) hit=\w+ prepare_us=\d+ upload_us=\d+ pos_x=([-\d.]+) pos_z=([-\d.]+)",t)
    assert "360 frames presentados" in t and len(positions)==24 and hashes
    images[label]=Image.open(path).convert("RGB")
    rows.append({"label":label,"hashes":hashes,"positions":positions})
assert rows[0]["positions"]==rows[1]["positions"]==rows[2]["positions"]
# Speculative reads can differ; all actual files share fingerprints; compare sets rather than count.
assert set(rows[0]["hashes"])==set(rows[1]["hashes"])==set(rows[2]["hashes"])
diff={k:ImageChops.difference(images["A"],im).getextrema() for k,im in images.items()}
result={"rows":rows,"pixel_max":diff,"same_positions":True,"same_hash_sets":True};(out/"results.json").write_text(json.dumps(result,indent=2))
print("24 positions equal; hash sets equal; RGB8:",diff);assert max(h for ranges in diff.values()for l,h in ranges)<=1