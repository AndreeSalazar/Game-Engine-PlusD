import bpy,pathlib,sys,struct,json
from mathutils import Vector,Matrix
p=pathlib.Path(sys.argv[sys.argv.index('--')+1]);out=pathlib.Path(sys.argv[sys.argv.index('--')+2]);bpy.ops.wm.read_factory_settings(use_empty=True);s=bpy.context.scene
def xyz(v):return (v[0],-v[2],v[1])
def material(color,params,emissive):
 key=(tuple(color),tuple(params),emissive)
 if key in mats:return mats[key]
 m=bpy.data.materials.new('CINE reference '+str(len(mats)));m.use_nodes=True;nt=m.node_tree
 if emissive:
  nt.nodes.clear();outn=nt.nodes.new('ShaderNodeOutputMaterial');em=nt.nodes.new('ShaderNodeEmission');em.inputs['Color'].default_value=(*color,1);em.inputs['Strength'].default_value=1
  geom=nt.nodes.new('ShaderNodeNewGeometry');mix=nt.nodes.new('ShaderNodeMixShader');black=nt.nodes.new('ShaderNodeBsdfDiffuse');black.inputs['Color'].default_value=(0,0,0,1);nt.links.new(geom.outputs['Backfacing'],mix.inputs[0]);nt.links.new(em.outputs['Emission'],mix.inputs[1]);nt.links.new(black.outputs[0],mix.inputs[2]);nt.links.new(mix.outputs[0],outn.inputs['Surface'])
 else:
  b=nt.nodes.get('Principled BSDF');b.inputs['Base Color'].default_value=(*color,1);b.inputs['Roughness'].default_value=params[0];b.inputs['Metallic'].default_value=params[1];b.inputs['IOR'].default_value=1.5;b.inputs['Specular IOR Level'].default_value=min(1,params[2]/.08)
 mats[key]=m;return m
mats={}
for file in ['Room-PBR.ashmesh','Emitters.ashmesh']:
 data=(p/'Assets'/file).read_bytes();magic,n,ni=struct.unpack_from('<4sII',data);stride=48 if magic==b'ASH2' else 36
 v=[struct.unpack_from('<'+str(stride//4)+'f',data,12+i*stride) for i in range(n)];ix=struct.unpack_from('<'+str(ni)+'I',data,12+n*stride);tri=[tuple(ix[i:i+3]) for i in range(0,ni,3)]
 me=bpy.data.meshes.new(file);me.from_pydata([xyz(x[:3]) for x in v],[],tri);me.update();o=bpy.data.objects.new(file,me);s.collection.objects.link(o)
 slots={}
 for poly,ids in zip(me.polygons,tri):
  vv=v[ids[0]];m=material(vv[6:9],vv[9:12] if stride==48 else (0,0,0),magic==b'ASH1')
  if m.name not in slots:slots[m.name]=len(me.materials);me.materials.append(m)
  poly.material_index=slots[m.name]
j=json.loads((p/'Assets'/'CineRoom.scene.json').read_text());c=j['authored_camera'];camd=bpy.data.cameras.new('QA matched camera');cam=bpy.data.objects.new('QA matched camera',camd);s.collection.objects.link(cam);eye,right,up,forward=[Vector(xyz(v)) for v in c['basis']];rot=Matrix((right,up,-forward)).transposed();cam.location=eye;cam.rotation_euler=rot.to_euler();camd.sensor_width=36;camd.lens=c['focal']*36/(2*(16/9));camd.clip_start=.025;camd.clip_end=100;s.camera=cam
w=bpy.data.worlds.new('CINE dark reference');w.use_nodes=True;w.node_tree.nodes.get('Background').inputs[0].default_value=(.03,.04,.06,1);w.node_tree.nodes.get('Background').inputs[1].default_value=.05;s.world=w
s.render.engine='CYCLES';s.cycles.device='CPU';s.cycles.samples=96;s.cycles.use_denoising=True;s.cycles.max_bounces=8;s.cycles.diffuse_bounces=4;s.render.threads_mode='FIXED';s.render.threads=4;s.render.resolution_x=960;s.render.resolution_y=540;s.render.resolution_percentage=100;s.render.image_settings.file_format='PNG';s.view_settings.view_transform='AgX';s.view_settings.look='None';s.render.filepath=str(out/'Room-Cycles-Reference.png')
bpy.context.preferences.filepaths.save_version=0;bpy.ops.wm.save_as_mainfile(filepath=str(out/'Room-Cycles-Reference.blend'),compress=True);bpy.ops.render.render(write_still=True);print('CYCLES_REFERENCE_OK',flush=True)
