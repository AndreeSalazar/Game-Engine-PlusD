"""Export three authored moving holds to generic PlusD PLSDIR01, model-local TRS.
No mesh, game rule, skinning inverse bind, or original .blend edits.
"""
import bpy, math, sys, struct, json, hashlib
from pathlib import Path
from mathutils import Matrix

out=Path(sys.argv[sys.argv.index("--")+1]).resolve()
assert not out.exists()
out.mkdir(parents=True)
rig=next(x for x in bpy.data.objects if x.type=="ARMATURE" and len(x.pose.bones)==115 and "REI" in x.name)
scene=bpy.context.scene
assert scene.render.fps==24 and scene.render.fps_base==1
nodes=list(rig.pose.bones);ids={b.name:i for i,b in enumerate(nodes)}
names=["M41 | Moving Hold | Calma","M41 | Moving Hold | Presion","M41 | Moving Hold | Recuperacion"]
observed=["root","pelvis","foot_l","foot_r","ball_l","ball_r","head","clavicle_l","clavicle_r"]
protected=observed[:6]
max_trs=[0.]
def components(m):
    loc,quat,scale=m.decompose();quat.normalize()
    values=tuple(loc)+(quat.x,quat.y,quat.z,quat.w)+tuple(scale)
    assert all(math.isfinite(v) for v in values)
    recomposed=Matrix.LocRotScale(loc,quat,scale)
    err=max(abs(m[i][j]-recomposed[i][j]) for i in range(4) for j in range(4))
    max_trs[0]=max(max_trs[0],err)
    assert err<0.0002,(err,values)
    return struct.pack("<10f",*values)
def local(b,rest=False):
    m=b.bone.matrix_local if rest else b.matrix
    if not b.parent:return m.copy()
    par=b.parent.bone.matrix_local if rest else b.parent.matrix
    return par.inverted()@m
bank=bytearray(b"PLSDIR01"+struct.pack("<III",len(nodes),24,len(names)))
for b in nodes:
    bank.extend(struct.pack("<i",ids[b.parent.name] if b.parent else -1))
    bank.extend(components(local(b,True)))
oracle=[]
for clip,name in enumerate(names):
    a=bpy.data.actions[name]
    rig.animation_data.action=a;rig.animation_data.action_slot=a.slots[0]
    text=name.encode("utf8");bank.extend(struct.pack("<II",len(text),73)+text)
    for f in range(1,74):
        scene.frame_set(f);bpy.context.view_layer.update()
        for b in nodes:
            bank.extend(components(local(b)))
        for name0 in observed:
            m=rig.pose.bones[name0].matrix
            oracle.append(" ".join([str(clip),str(f-1),str(ids[name0])]+[f"{m[row][col]:.9g}" for col in range(4) for row in range(4)]))
(out/"Rei-M41.plsdir").write_bytes(bank)
(out/"oracle.tsv").write_text("\n".join(oracle)+"\n",encoding="utf8")
manifest=dict(nodes=len(nodes),fps=24,clips=names,frames=73,bytes=len(bank),sha256=hashlib.sha256(bank).hexdigest(),
             oracle_matrices=len(oracle),max_local_trs_error=max_trs[0],indices={n:ids[n] for n in observed},protected=[ids[n] for n in protected],
             world_scale=list(rig.matrix_world.to_scale()))
(out/"manifest.json").write_text(json.dumps(manifest,ensure_ascii=False,indent=2),encoding="utf8")
print("DIRECTOR_BANK",json.dumps(manifest,ensure_ascii=False))
