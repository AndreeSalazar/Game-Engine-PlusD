"""Blender moving-hold authoring, on a copy of user's 115-bone Rei rig.
Run Blender --background <source> --disable-autoexec --python this.py -- <new.blend>.
Never overwrites input or existing output. The three actions are not runtime exports.
"""
import bpy, math, sys, json
from pathlib import Path
from mathutils import Quaternion, Vector

dest=Path(sys.argv[sys.argv.index("--")+1]).resolve()
assert not dest.exists(),dest
assert dest!=Path(bpy.data.filepath).resolve()
dest.parent.mkdir(parents=True,exist_ok=True)
rig=next(o for o in bpy.data.objects if o.type=="ARMATURE" and len(o.pose.bones)==115 and "REI" in o.name)
scene=bpy.context.scene
source=rig.animation_data.action
assert source and source.name.startswith("M39"),source
slot=rig.animation_data.action_slot
original_names={a.name for a in bpy.data.actions}
bones=list(rig.pose.bones)
assert all(b.rotation_mode=="QUATERNION" for b in bones),"author rig rotation contract"
protected=("root","pelvis","foot_l","foot_r","ball_l","ball_r")
variants=[
    ("M41 | Moving Hold | Calma",1,1,0.65),
    ("M41 | Moving Hold | Presion",17,2,1.0),
    ("M41 | Moving Hold | Recuperacion",45,1,0.8),
]
manifest={"source":Path(bpy.data.filepath).name,"rig":rig.name,"bones":len(bones),"source_actions":len(original_names),"fps":24,"variants":[]}
# Snapshot original poses before creating any active action.
snapshots={}
for name,source_frame,stride,amp in variants:
    rig.animation_data.action=source
    if slot:rig.animation_data.action_slot=slot
    scene.frame_set(source_frame)
    bpy.context.view_layer.update()
    snapshots[name]=[(b.location.copy(),b.rotation_quaternion.copy(),b.scale.copy()) for b in bones]
scene.render.fps=24;scene.render.fps_base=1.0

def pulse(u):
    # Raised-cosine envelope: zero and zero slope at both loop boundaries.
    return (0.5-0.5*math.cos(2*math.pi*u))
def delta(bone,u,amp,kind):
    e=pulse(u)
    breath=e*math.sin(4*math.pi*u)
    drift=e*math.sin(2*math.pi*u)
    settle=e*math.sin(6*math.pi*u+0.4)
    if kind==1: # tense upper body, small deliberately asymmetrical motion
        breath*=0.6
        drift+=0.65*e
    if kind==2: # recovery: shoulders relax; look off axis, then return
        drift-=0.6*e
    # Local angular offsets (degrees). Lower body and root are never modified.
    params={
       "spine_03":(0.9*breath,0.,0.5*drift),
       "spine_04":(1.3*breath,0.2*drift,0.6*drift),
       "spine_05":(0.8*breath,0.,0.3*settle),
       "neck_01":(-0.65*breath,0.4*drift,0.2*settle),
       "head":(-1.4*drift,1.6*drift,0.5*settle),
       "clavicle_l":(0.75*breath,0.,0.9*drift),
       "clavicle_r":(-0.55*breath,0.,-0.6*drift),
       "mech_eye_l":(0.6*settle,0.9*drift,0.),
       "mech_eye_r":(0.6*settle,0.9*drift,0.),
    }
    if bone.startswith("mech_hair"):
        # Restrained, delayed secondary motion. No translation/scale.
        lag=e*math.sin(4*math.pi*u-0.65)
        return (0.45*amp*lag,0.,0.35*amp*settle)
    return tuple(amp*v for v in params.get(bone,(0.,0.,0.)))

for index,(name,source_frame,stride,amp) in enumerate(variants):
    rig.animation_data.action=None
    base=snapshots[name]
    action=None
    for frame in range(1,74,stride):
        u=(frame-1)/72
        scene.frame_set(frame)
        for b,(loc,q,scale) in zip(bones,base):
            b.location=loc
            angles=delta(b.name,u,amp,index)
            dq=Quaternion((1,0,0),math.radians(angles[0])) @ Quaternion((0,1,0),math.radians(angles[1])) @ Quaternion((0,0,1),math.radians(angles[2]))
            b.rotation_quaternion=(q@dq).normalized()
            b.scale=scale
            b.keyframe_insert("location",frame=frame,group=b.name)
            b.keyframe_insert("rotation_quaternion",frame=frame,group=b.name)
            b.keyframe_insert("scale",frame=frame,group=b.name)
        if action is None:
            action=rig.animation_data.action
            assert action
            action.name=name
            action.use_fake_user=True
    assert action.name==name
    slot_new=rig.animation_data.action_slot
    curves=[fc for layer in action.layers for strip in layer.strips for bag in [strip.channelbag(slot_new)] if bag for fc in bag.fcurves]
    assert curves
    for fc in curves:
        for k in fc.keyframe_points:
            k.interpolation="CONSTANT" if stride==2 else "LINEAR"
    # Verify all bones evaluated, exact protected foot world transforms and
    # smooth return to the starting pose; no zero/NaN quaternions.
    scene.frame_set(1);bpy.context.view_layer.update()
    m0={n:rig.pose.bones[n].matrix.copy() for n in protected}
    all0={b.name:b.matrix.copy() for b in bones}
    max_protected=0.;max_head=0.
    for frame in range(1,74):
        scene.frame_set(frame);bpy.context.view_layer.update()
        for b in bones:assert all(math.isfinite(v) for row in b.matrix for v in row)
        for n in protected:
            distance=(rig.pose.bones[n].matrix.translation-m0[n].translation).length
            max_protected=max(max_protected,distance)
        max_head=max(max_head,(rig.pose.bones["head"].matrix.translation-all0["head"].translation).length)
    scene.frame_set(73);bpy.context.view_layer.update()
    endpoint=max(abs(rig.pose.bones[n].matrix[i][j]-all0[n][i][j]) for n in all0 for i in range(4) for j in range(4))
    assert max_protected<1e-5,(name,max_protected)
    assert endpoint<1e-4,(name,endpoint)
    assert max_head>1e-5,(name,max_head)
    manifest["variants"].append({"name":name,"base_frame":source_frame,"authored_pose_hz":24//stride,
        "frames":73,"seconds":3,"keyed_samples":len(range(1,74,stride)),"fcurves":len(curves),
        "protected_max_model_translation":max_protected,"head_max_model_translation":max_head,"loop_matrix_error":endpoint})
assert original_names.issubset({a.name for a in bpy.data.actions})
scene.frame_start=1;scene.frame_end=73
# Open the expressive tension example; all former actions remain available.
rig.animation_data.action=bpy.data.actions[variants[1][0]]
rig.animation_data.action_slot=rig.animation_data.action.slots[0]
scene.frame_set(20)
bpy.ops.wm.save_as_mainfile(filepath=str(dest),copy=True,relative_remap=True)
assert dest.exists()
dest.with_suffix(".json").write_text(json.dumps(manifest,indent=2,ensure_ascii=False),encoding="utf8")
print("MOVING_HOLD_OK",json.dumps(manifest,ensure_ascii=True))
