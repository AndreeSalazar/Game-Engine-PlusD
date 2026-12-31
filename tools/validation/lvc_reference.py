"""Original concentric polygon-prism LOD fixture, no game assets.
ASH1 layout: 9 float32 attributes: position, normal, RGB; u32 indices.
For nested polygons inscribed in radius r, sagitta bounds deviation from
the continuous circle and therefore overestimates deviation to high LOD.
"""
import math
import pathlib
import struct
import subprocess
import sys
import json

def mesh(path, n, r=15):
    verts, indices = [], []
    for i in range(n):
        a=2*math.pi*i/n
        x,z=r*math.cos(a),r*math.sin(a)
        for y in (0., 30.):
            verts.append((x,y,z,math.cos(a),0.,math.sin(a),0.3,0.6,0.8))
    for i in range(n):
        k=2*i; j=2*((i+1)%n)
        indices.extend((k,k+1,j,k+1,j+1,j))
    # Caps use independent normals and vertices.
    for top in (False,True):
        base=len(verts); y=30. if top else 0.; normal=1. if top else -1.
        verts.append((0.,y,0.,0.,normal,0.,0.3,0.6,0.8))
        for i in range(n):
            a=2*math.pi*i/n
            verts.append((r*math.cos(a),y,r*math.sin(a),0.,normal,0.,0.3,0.6,0.8))
        for i in range(n):
            j=base+1+i; k=base+1+(i+1)%n
            indices.extend((base,k,j) if top else (base,j,k))
    assert all(math.isfinite(v) for vert in verts for v in vert)
    assert max(indices)<len(verts)
    for i in range(0,len(indices),3):
        a,b,c=(verts[j] for j in indices[i:i+3])
        u=[b[k]-a[k] for k in range(3)]
        v=[c[k]-a[k] for k in range(3)]
        normal=(u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0])
        assert sum(normal[k]*(a[k+3]+b[k+3]+c[k+3]) for k in range(3))>0
    raw=struct.pack("<4sII",b"ASH1",len(verts),len(indices))
    raw+=b"".join(struct.pack("<9f",*v) for v in verts)
    raw+=struct.pack(f"<{len(indices)}I",*indices)
    path.write_bytes(raw)
    return {"n":n,"vertices":len(verts),"triangles":len(indices)//3,"bytes":len(raw),"error_bound_m":r*(1-math.cos(math.pi/n))+0.00001}

def main():
    exe=pathlib.Path(sys.argv[1]).resolve()
    out=pathlib.Path(sys.argv[2]).resolve()
    out.mkdir(parents=True,exist_ok=False)
    paths=[out/f"{t}.ash" for t in ("low","medium","high")]
    records=[mesh(p,n) for p,n in zip(paths,(8,32,128))]
    args=[str(exe),*map(str,paths),str(records[0]["error_bound_m"]),str(records[1]["error_bound_m"])]
    p=subprocess.run(args,capture_output=True,text=True,check=True)
    for t in ("Low","Medium","High"):
        assert f"active={t}" in p.stdout
    bad=subprocess.run([str(exe),str(paths[0]),str(paths[0]),str(paths[2]),"1","0.2"],capture_output=True,text=True)
    assert bad.returncode!=0
    (out/"result.json").write_text(json.dumps({"assets":records,"exam":p.stdout,"duplicate_rejected":True},indent=2))
    print(p.stdout)
    print(json.dumps(records))
if __name__=="__main__":
    main()
