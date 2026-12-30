"""N02 CPU ASH conversion oracle on real PlusD inspection path; no GPU windows."""
import json,os,re,statistics,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]);exe=Path(sys.argv[2]);out=Path(sys.argv[3]);out.mkdir(exist_ok=False)
banks={"cohort":root/"No incluye/Loading-05/Cohort/QA-Loading-Corridor",
       "encounter":root/"No incluye/H5-C06-09/QA-Encuentro-02","s17":root/"No incluye/H5-C06-09/QA-S17-Cine-Accent"}
modes=["legacy","block-rust","block-nasm"]
def run(name,bank,mode,hashes=False,number=0):
    env={k:v for k,v in os.environ.items() if not k.startswith("PLUSD_")}
    env["PLUSD_ASH_DECODE"]=mode
    env["PLUSD_ASH_DECODE_HASH" if hashes else "PLUSD_ASH_DECODE_AUDIT"]="1"
    p=subprocess.run([str(exe),"--inspect-project",str(bank),"--surface-quality","standard"],env=env,cwd=root,capture_output=True,text=True,encoding="utf8",errors="replace",timeout=60)
    log=out/f"{name}-{mode}-{number}-{'hash' if hashes else 'timing'}.log";log.write_text(p.stderr,encoding="utf8")
    assert p.returncode==0,(name,mode,p.stderr)
    j=json.loads(p.stdout);scene=j["scene"]
    if hashes:
        values=re.findall(r"C07_ASH_HASH vertices=(\d+) indices=(\d+) ash2=(true|false) hash=([0-9a-f]+)",p.stderr)
        assert values
        return values
    values=[(m,int(v),int(i),a=="true",int(ns))for m,v,i,a,ns in re.findall(r"C07_ASH_DECODE mode=(\w+) vertices=(\d+) indices=(\d+) ash2=(true|false) elapsed_ns=(\d+)",p.stderr)]
    assert values
    if mode=="block-nasm":assert all(m=="Nasm" for m,v,i,a,ns in values if a),values
    if mode=="block-rust":assert all(m=="Rust" for m,v,i,a,ns in values)
    if mode=="legacy":assert all(m=="Legacy" for m,v,i,a,ns in values)
    layer_us=[float(x["prepare_us"])for x in scene["layers"]]
    row={"bank":name,"mode":mode,"rows":len(values),"ash2_rows":sum(a for m,v,i,a,ns in values),
         "decode_sum_us":sum(ns for m,v,i,a,ns in values)/1000,"decode_ash2_median_us":statistics.median([ns for m,v,i,a,ns in values if a])/1000 if any(a for m,v,i,a,ns in values) else None,
         "layer_prepare_sum_us":sum(layer_us),"geometry_bytes":scene["layer_geometry_bytes"],"values":values}
    return row
hash_results={}
for name,bank in banks.items():
    vals=[run(name,bank,m,True)for m in modes]
    assert vals[0]==vals[1]==vals[2],(name,[len(v)for v in vals])
    hash_results[name]={"files_observed":len(vals[0]),"ash2":sum(x[2]=="true" for x in vals[0]),"equal_hashes":True}
    print(name,hash_results[name],flush=True)
for m in modes:run("cohort",banks["cohort"],m,False,0)
rows=[]
for i,mode in enumerate(modes+list(reversed(modes))+modes+list(reversed(modes)),1):
    r=run("cohort",banks["cohort"],mode,False,i);rows.append(r);print({k:v for k,v in r.items()if k!="values"},flush=True)
summary={m:{k:statistics.median([r[k]for r in rows if r["mode"]==m])for k in ("decode_sum_us","decode_ash2_median_us","layer_prepare_sum_us")}for m in modes}
(out/"results.json").write_text(json.dumps({"hashes":hash_results,"runs":rows,"summary":summary},indent=2))
print(summary,flush=True)