"""Blender 5.x authored LVC asset family. Original industrial sentinel/tower.
All levels keep every large component and material. Only round cross sections
change segment count; the circle/ellipse sagitta gives a conservative per-piece
surface bound relative to the high polygon. No external assets or textures.
"""
import bpy, math, json, pathlib, struct, sys
from mathutils import Vector
OUT=pathlib.Path(sys.argv[sys.argv.index("--")+1]).resolve()
OUT.mkdir(parents=True,exist_ok=False)
ASSETS=OUT/"Assets";ASSETS.mkdir()
(OUT/"ProjectSettings").mkdir()
bpy.ops.wm.read_factory_settings(use_empty=True)
palette={
 "steel":((.16,.24,.33),(.43,.65,.055)),
 "dark":((.055,.075,.11),(.53,.4,.045)),
 "paint":((.66,.23,.06),(.48,.17,.045)),
 "cyan":((.055,.65,.72),(.25,.05,.045)),
 "light":((.55,.62,.68),(.3,.32,.045)),
}
materials={}
for name,(rgb,pbr) in palette.items():
 m=bpy.data.materials.new(name);m.diffuse_color=(*rgb,1);m.use_nodes=True
 bs=m.node_tree.nodes.get("Principled BSDF");bs.inputs["Base Color"].default_value=(*rgb,1);bs.inputs["Roughness"].default_value=pbr[0];bs.inputs["Metallic"].default_value=pbr[1]
 materials[name]=m

def box_parts_titan():
    p=[]
    def b(name,xyz,size,mat):p.append((name,"box",xyz,size,mat))
    def c(name,xyz,size,mat):p.append((name,"cyl",xyz,size,mat))
    for side in (-1,1):
        x=side*3.1
        b("foot",(x,1.1,-.5),(4.5,2.2,5.1),"dark")
        c("ankle",(x,3.3,0),(2.75,2.1,2.75),"paint")
        c("leg",(x,8.0,0),(3.45,8.8,3.45),"steel")
        b("shinguard",(x,7.1,-1.65),(2.9,5,.55),"light")
        c("knee",(x,12.3,0),(4.1,2.0,4.1),"dark")
        b("thigh",(x,15,0),(3.8,4,3.4),"steel")
        c("shoulder",(side*7.0,24.3,0),(5.0,3.0,4.8),"paint")
        c("arm",(side*8.6,19.7,0),(3.0,6.0,3.0),"steel")
        b("arm-band",(side*8.6,16.5,0),(3.4,2.0,3.2),"dark")
        b("hand",(side*8.6,14.5,0),(2.8,2.8,2.8),"dark")
        b("vent",(side*2.5,24,-3.1),(1.1,4.0,.5),"cyan")
    b("pelvis",(0,17.5,0),(9,3.5,5),"dark")
    c("torso",(0,23,0),(11,8.0,6),"steel")
    b("chest",(0,23,-3.15),(6.2,4.7,.9),"paint")
    b("window",(0,23,-3.75),(3.5,1.8,.35),"cyan")
    b("spine",(0,23,3.5),(4,8,2.0),"dark")
    c("neck",(0,27.7,0),(2.9,2,2.9),"dark")
    b("head",(0,30.0,0),(5,3.6,4.2),"steel")
    b("visor",(0,30,-2.2),(4.15,1,.35),"cyan")
    b("crown",(0,32,0),(3.3,.7,3.2),"paint")
    return p

def tower_parts():
    p=[]
    def b(name,xyz,size,mat):p.append((name,"box",xyz,size,mat))
    def c(name,xyz,size,mat):p.append((name,"cyl",xyz,size,mat))
    b("foundation",(0,1,0),(13,2,13),"dark")
    c("core",(0,15,0),(10,26,10),"steel")
    for y in (4,11,18,25):
        c("ring",(0,y,0),(11.6,1.1,11.6),"paint")
        for side in (-1,1):
            b("window",(side*3.2,y+2,-4.5),(1.6,2.8,.8),"cyan")
    for x in (-4.0,4.0):
        for z in (-4.0,4.0):b("support",(x,14,z),(1,24,1),"dark")
    c("roof",(0,29.2,0),(11.8,2.4,11.8),"light")
    c("spire",(0,33,0),(3,6,3),"dark")
    b("beacon",(0,36,0),(1.8,1.4,1.8),"cyan")
    return p

def eng(v):return (v.x,v.z,-v.y)
def build(kind,parts,n,tier):
    collection=bpy.data.collections.new(f"{kind}-{tier}")
    bpy.context.scene.collection.children.link(collection)
    records=[]
    for name,shape,xyz,size,mat in parts:
        loc=(xyz[0],-xyz[2],xyz[1])
        if shape=="box":bpy.ops.mesh.primitive_cube_add(size=1,location=loc);base=1.
        else:bpy.ops.mesh.primitive_cylinder_add(vertices=n,radius=1,depth=1,location=loc);base=2.
        o=bpy.context.object;o.name=f"{kind}-{tier}-{name}"
        o.scale=(size[0]/base,size[2]/base,size[1])
        o.data.materials.append(materials[mat])
        for coll in list(o.users_collection):coll.objects.unlink(o)
        collection.objects.link(o)
        bpy.context.view_layer.update()
        mesh=o.data;mesh.calc_loop_triangles()
        nm=o.matrix_world.to_3x3().inverted().transposed()
        color,pbr=palette[mat]
        for tri in mesh.loop_triangles:
            normal=eng((nm@tri.normal).normalized())
            for vi in tri.vertices:
                pos=eng(o.matrix_world@mesh.vertices[vi].co)
                records.append((*pos,*normal,*color,*pbr))
    # Only reference collections visible in the saved workshop.
    collection.hide_render=tier!="high"
    collection.hide_viewport=tier!="high"
    # Separate the two reference models in the preview only, AFTER export.
    if kind=="Tower":
        for o in collection.objects:o.location.x+=32.
    max_radius=max(max(size[0],size[2])/2 for _,shape,_,size,_ in parts if shape=="cyl")
    error=max_radius*(1-math.cos(math.pi/n))+0.0001
    return records,error

models={}
for kind,parts in (("Sentinel",box_parts_titan()),("Tower",tower_parts())):
    models[kind]=[build(kind,parts,n,tier) for tier,n in zip(("low","medium","high"),(4,12,48))]
# Save actual Blender mesh source for future review, not the user's project.
bpy.ops.wm.save_as_mainfile(filepath=str(OUT/"LVC-Workshop.blend"))
def export(records,path,x,z,scale):
    values=[(a*scale+x,b*scale,c*scale+z,*rest) for a,b,c,*rest in records]
    # Deduplicate exact vertex attribute words, preserving flat normals/materials.
    verts=[];lookup={};indices=[]
    for v in values:
        b=struct.pack("<12f",*v)
        if b not in lookup:lookup[b]=len(verts);verts.append(b)
        indices.append(lookup[b])
    raw=struct.pack("<4sII",b"ASH2",len(verts),len(indices))+b"".join(verts)+struct.pack(f"<{len(indices)}I",*indices)
    path.write_bytes(raw)
    positions=[struct.unpack_from("<3f",v) for v in verts]
    bounds=[[fn(v[i] for v in positions) for i in range(3)] for fn in (min,max)]
    return {"file":path.name,"bounds":bounds,"vertices":len(verts),"triangles":len(indices)//3,
            "source_bytes":len(raw),"gpu_bytes":len(verts)*68+len(indices)*4}
layers=[]; stats=[]
# 8 front, 8 rear, distinct authored geometries and world placements.
for i in range(16):
    side=-1 if i<8 else 1
    j=i%8
    kind="Sentinel" if j in (2,5) else "Tower"
    x=(-1 if j%2==0 else 1)*(12+j*5)
    z=side*(27+j*19)
    scale=(.45 if j<2 else .8 if j<4 else 1.15 if j<6 else 1.5)
    records=[]
    for (rows,err),tier in zip(models[kind],("low","medium","high")):
        path=ASSETS/f"{i:02}-{kind}-{tier}.ashmesh"
        r=export(rows,path,x,z,scale)
        r["error_m"]=0. if tier=="high" else err*scale+0.0005
        records.append(r)
    b=records[2]["bounds"]
    assert records[0]["gpu_bytes"]<=records[1]["gpu_bytes"]<=records[2]["gpu_bytes"]
    layers.append({"file":records[2]["file"],"material":438,"bounds":[b[0][0],b[0][2],b[1][0],b[1][2]],
      "lvc":{"version":1,"importance":1.5 if kind=="Sentinel" else 1.,"retain_offscreen_medium":kind=="Sentinel","low":{"file":records[0]["file"],"error_m":records[0]["error_m"]},
      "medium":{"file":records[1]["file"],"error_m":records[1]["error_m"]},"bounds3":b}})
    stats.append({"id":i,"kind":kind,"tiers":records})
scene={"origin":[0,0],"step":[32,32],"shape":[65,65],"heights":[0.]*4225,"water":[-38,-75,38,75,.018],
 "props":{"source":"LVC field placeholder","vertices":[[0,0,0,0,1,0,.5,.5,.5],[1,0,0,0,1,0,.5,.5,.5],[0,0,1,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
 "layers":layers,"authored_camera":{"basis":[[0,2,0],[1,0,0],[0,1,0],[0,0,-1]],"focal":1,"near":.03,"far":2500}}
(ASSETS/"Sector.scene.json").write_text(json.dumps(scene))
(OUT/"ProjectSettings/Project.json").write_text(json.dumps({"format_version":1,"name":"QA-LVC-Field","start_scene":"Assets/Sector.scene.json","window_size":[1280,720]}))
base=sum(s["tiers"][0]["gpu_bytes"] for s in stats)
(OUT/"authoring.json").write_text(json.dumps({"blender":bpy.app.version_string,"models":stats,"base_payload":base,
  "base_source":sum(s["tiers"][0]["source_bytes"] for s in stats)},indent=2))
print("LVC_BLENDER",bpy.app.version_string,"chains",len(stats),"base_payload",base)
