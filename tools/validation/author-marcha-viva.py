"""M42: artistic full-body stride on the user's existing M40 skin bank.
Run in Blender with the original Portar rig, -- source.locomocion bone_names.json new_dir.
Only the 25 walk matrices of the upper body are changed; feet/hips/idle/action
banks and skin weights remain byte-identical. This is visual character motion.
"""
from pathlib import Path
import bpy, struct, math, json, hashlib,sys
from mathutils import Matrix as M,Vector as V,Quaternion as Q
src, names_path, out = map(lambda p:Path(p).resolve(),sys.argv[sys.argv.index("--")+1:])
assert not out.exists(),out
data=src.read_bytes(); result=bytearray(data)
names=json.loads(names_path.read_text(encoding="utf-8-sig"))["bones"]
rig=bpy.data.objects["REI VOXEL | rig original 115"]
bones=list(rig.data.bones)
assert names==[b.name for b in bones]
_,nv,nj,nw,duration,*_=struct.unpack_from("<IIII4fI",data)
assert nj==115 and nw==25 and .1<duration<10
start=36+nv*20;end=start+48*nj*nw
assert end<len(data)
basis=M(((1,0,0,0),(0,0,1,0),(0,-1,0,0),(0,0,0,1)))@M.Scale(.976,4)
bind=[basis@rig.matrix_world@b.matrix_local for b in bones]
ids={n:i for i,n in enumerate(names)}
def pos(n,mats):return mats[ids[n]]@bind[ids[n]].translation
def read_pose(f):
    at=start+f*48*nj
    return [M((v[:4],v[4:8],v[8:],(0,0,0,1))) for v in struct.iter_unpack("<12f",data[at:at+48*nj])]
def pack(mats):
    v=[x for m in mats for row in m[:3] for x in row]
    assert len(v)==1380 and all(math.isfinite(x) and abs(x)<20 for x in v)
    return struct.pack("<1380f",*v)
def rigid(pivot,yaw,pitch,roll,shift):
    return M.Translation(shift)@M.Translation(pivot)@M.Rotation(yaw,4,"Y")@M.Rotation(pitch,4,"X")@M.Rotation(roll,4,"Z")@M.Translation(-pivot)
def map_seg(a,b,A,B):
    return M.Translation(A)@(b-a).rotation_difference(B-A).to_matrix().to_4x4()@M.Translation(-a)
def descendants(n):return {ids[n],*(ids[b.name] for b in rig.data.bones[n].children_recursive)}
head=descendants("neck_01")
arm={}
for side in "rl":
    hand=descendants("hand_"+side)
    lower={ids["lowerarm_"+side],ids["lowerarm_twist_01_"+side],ids["lowerarm_twist_02_"+side]}
    upper={ids["upperarm_"+side],ids["upperarm_twist_01_"+side],ids["upperarm_twist_02_"+side]}
    # Sleeves follow their actual upper/lower ancestor if present.
    for bone in bones:
        if bone.name.startswith("mech_sleeve") and bone.name.endswith("_"+side):
            parent=bone
            while parent.parent:
                parent=parent.parent
                if ids[parent.name] in hand:
                    hand.add(ids[bone.name]);break
                if ids[parent.name] in lower:
                    lower.add(ids[bone.name]);break
                if ids[parent.name] in upper:
                    upper.add(ids[bone.name]);break
    assert not (hand&lower or hand&upper or upper&lower)
    arm[side]=(upper,lower,hand)
# Upper spine + shoulders + head, hands and sleeve attachments only.
upper_body=set(range(2,86))|set(range(102,108))
assert head<=upper_body
assert all((a|b|c)<=upper_body for a,b,c in arm.values())
stats=[];points={"before":[],"after":[]}; rotations={"before":[],"after":[]}
for f in range(nw):
    old=read_pose(f)
    t=math.tau*(0 if f==nw-1 else f/(nw-1))
    step=math.sin(t);cross=math.cos(t);bounce=math.cos(2*t)
    pivot=pos("spine_02",old)
    # Additional opposite rib-cage motion over the authored hip/leg stride.
    yaw=.105*step;pitch=.044*bounce;roll=.078*cross
    shift=V((.022*cross,-.018*bounce,.008*step))
    chest=rigid(pivot,yaw,pitch,roll,shift)
    # Pair of hands keeps one rigid visual reference but counterbalances torso.
    # If an arm cannot reach, gradually move the pair toward the chest delta.
    solutions=None
    for ratio in (.58,.72,.86,1.):
        extra=1.-ratio
        carry=rigid(pivot,yaw*ratio+.028*step*extra,pitch*ratio,roll*ratio,
                    shift*ratio+V((0.,.018*math.sin(2*t+.45)*extra,.014*cross*extra)))
        trial={}
        for side in "rl":
            a,b,c=[pos(n+"_"+side,old) for n in ("upperarm","lowerarm","hand")]
            A=chest@a;C=carry@c
            x=(b-a).length;z=(c-b).length;dist=(C-A).length
            if not abs(x-z)+1e-6<dist<x+z-1e-6:break
            axis=(C-A).normalized()
            pole=chest.to_3x3()@(b-a)
            pole-=axis*pole.dot(axis)
            if pole.length<1e-6:break
            pole.normalize()
            d=(dist*dist+x*x-z*z)/(2*dist)
            B=A+axis*d+pole*math.sqrt(max(0.,x*x-d*d))
            trial[side]=(a,b,c,A,B,C,map_seg(a,b,A,B),map_seg(b,c,B,C))
        if len(trial)==2:
            solutions=trial;break
    assert solutions is not None,("unreachable",f)
    q=list(old)
    for i in upper_body:
        w={ids["spine_01"]:0.15,ids["spine_02"]:0.38,ids["spine_03"]:0.68,ids["spine_04"]:0.90}.get(i,1.)
        q[i]=rigid(pivot,yaw*w,pitch*w,roll*w,shift*w)@old[i]
    for side,(a,b,c,A,B,C,up,lo) in solutions.items():
        u,l,h=arm[side]
        for i in u:q[i]=up@old[i]
        for i in l:q[i]=lo@old[i]
        for i in h:q[i]=carry@old[i]
    # Head counterbalances the torso, avoiding a rigid helmet sweep.
    neck=pos("neck_01",q)
    counter=rigid(neck,-.067*step,-.025*bounce,-.047*cross,V((0,0,0)))
    for i in head:q[i]=counter@q[i]
    pair_before=pos("hand_l",old)-pos("hand_r",old)
    pair_after=pos("hand_l",q)-pos("hand_r",q)
    pair_error=(pair_after-carry.to_3x3()@pair_before).length
    joint_error=0.
    for side,(a,b,c,A,B,C,up,lo) in solutions.items():
        joint_error=max(joint_error,(pos("upperarm_"+side,q)-A).length,(pos("lowerarm_"+side,q)-B).length,
                        (pos("hand_"+side,q)-C).length,(up@b-B).length,(lo@c-C).length)
    assert max(pair_error,joint_error)<1e-5,(f,pair_error,joint_error)
    packed=pack(q)
    at=start+f*48*nj
    # Byte-level equality for protected root, pelvis, feet, leg and control matrices.
    for i in range(nj):
        if i not in upper_body:
            assert packed[i*48:(i+1)*48]==data[at+i*48:at+(i+1)*48],(f,names[i])
    result[at:at+48*nj]=packed
    for group,mats in [("before",old),("after",q)]:
        points[group].append({n:list(pos(n,mats)) for n in ("spine_05","head","clavicle_l","clavicle_r","hand_l","hand_r")})
        rotations[group].append({n:mats[ids[n]].to_quaternion() for n in ("spine_05","head","clavicle_l","clavicle_r")})
    stats.append({"frame":f,"pair_error_m":pair_error,"joint_error_m":joint_error,"carry_ratio":ratio})
assert result[:start]==data[:start] and result[end:]==data[end:]
first=struct.unpack_from("<1380f",result,start)
last=struct.unpack_from("<1380f",result,start+24*48*nj)
loop=max(abs(a-b) for a,b in zip(first,last))
assert loop<1e-4,loop
def span(group,n):
    vals=[V(x[n]) for x in points[group]]
    return max((a-b).length for a in vals for b in vals)
def angle_range(group,n):
    qs=[v[n] for v in rotations[group]]
    return math.degrees(max(2*math.acos(min(1.,abs(a.dot(b)))) for a in qs for b in qs))
assert span("after","spine_05")>span("before","spine_05"),"torso translation must increase"
assert angle_range("after","spine_05")>1.25*angle_range("before","spine_05"),"torso rotation must increase"
out.mkdir(parents=True)
target=out/"Rei-M42.locomocion";target.write_bytes(result)
report={"source":str(src.name),"source_sha256":hashlib.sha256(data).hexdigest(),"output_sha256":hashlib.sha256(result).hexdigest(),"vertices":nv,"joints":nj,"walk_frames":nw,"walk_duration":duration,
        "protected_bytes":len(data)-(end-start)+nw*(nj-len(upper_body))*48,"idle_action_tail_identical":True,
        "loop_matrix_error":loop,"max_hand_pair_error_m":max(p["pair_error_m"] for p in stats),"max_arm_joint_error_m":max(p["joint_error_m"] for p in stats),
        "angular_range_deg":{n:{"before":angle_range("before",n),"after":angle_range("after",n)} for n in rotations["before"][0]},"ranges_m":{n:{"before":span("before",n),"after":span("after",n)} for n in points["before"][0]},"frames":stats}
(out/"M42-evidence.json").write_text(json.dumps(report,indent=2))
print("M42",json.dumps({k:v for k,v in report.items() if k!="frames"}))
