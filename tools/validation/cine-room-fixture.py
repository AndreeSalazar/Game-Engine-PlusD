from pathlib import Path
import sys,json,struct,math
p=Path(sys.argv[1]);a=p/'Assets';a.mkdir();(p/'ProjectSettings').mkdir()
def dump(f,x):f.write_text(json.dumps(x,indent=2),encoding='utf8')
def mesh(name,quads,pbr=False):
 vs=[];ix=[]
 for points,n,c,params in quads:
  o=len(vs);vs.extend((*v,*n,*c,*params) if pbr else (*v,*n,*c) for v in points);ix.extend(o+j for j in [0,1,2,0,2,3])
 data=struct.pack('<4sII',b'ASH2' if pbr else b'ASH1',len(vs),len(ix))+b''.join(struct.pack('<'+'f'*len(v),*v) for v in vs)+struct.pack('<'+'I'*len(ix),*ix)
 (a/name).write_bytes(data)
def quad(points,n,c,rough=.7,metal=0,f0=.04):return (points,n,c,(rough,metal,f0))
floor=quad([(-3.5,0,-3),( -3.5,0,3),(3.5,0,3),(3.5,0,-3)],(0,1,0),(.48,.48,.48))
wall=quad([(-3,0,2.6),(-3,2.8,2.6),(3,2.8,2.6),(3,0,2.6)],(0,0,-1),(.72,.72,.72))
# Physical blocker: six opaque faces. A black basalt-like obstacle.
def box(x0,x1,y0,y1,z0,z1,c):
 return [
 quad([(x0,y0,z0),(x0,y1,z0),(x1,y1,z0),(x1,y0,z0)],(0,0,-1),c),
 quad([(x1,y0,z1),(x1,y1,z1),(x0,y1,z1),(x0,y0,z1)],(0,0,1),c),
 quad([(x0,y0,z1),(x0,y1,z1),(x0,y1,z0),(x0,y0,z0)],(-1,0,0),c),
 quad([(x1,y0,z0),(x1,y1,z0),(x1,y1,z1),(x1,y0,z1)],(1,0,0),c),
 quad([(x0,y1,z0),(x0,y1,z1),(x1,y1,z1),(x1,y1,z0)],(0,1,0),c),
 quad([(x0,y0,z1),(x0,y0,z0),(x1,y0,z0),(x1,y0,z1)],(0,-1,0),c)]
mesh('Room-PBR.ashmesh',[floor,wall]+box(-.65,.12,0,1.35,.1,.62,(.13,.16,.19))+box(.5,1.15,0,.53,.8,1.3,(.25,.28,.31)),True)
# Actual emissive geometry facing inward. No artificial point source.
q1=quad([(-3.1,.4,-.35),(-3.1,2.3,-.35),(-3.1,2.3,.8),(-3.1,.4,.8)],(1,0,0),(.12,4.5,7.))
q2=quad([(3.1,.6,.8),(3.1,2.4,.8),(3.1,2.4,-.4),(3.1,.6,-.4)],(-1,0,0),(7.,1.8,.12))
mesh('Emitters.ashmesh',[q1,q2])
# Minimal invisible prop for layer contract, outside all scene activity.
v=[(100.,-100.,100.,0.,1.,0.,0.,0.,0.),(100.1,-100.,100.,0.,1.,0.,0.,0.,0.),(100.,-100.,100.1,0.,1.,0.,0.,0.,0.)]
(a/'Proxy.ashmesh').write_bytes(struct.pack('<4sII',b'ASH1',3,3)+b''.join(struct.pack('<9f',*x) for x in v)+struct.pack('<3I',0,1,2))
forward=[0.,-.06,1.];norm=math.sqrt(1.0036);forward=[x/norm for x in forward];up=[0.,forward[2],-forward[1]]
layers=[{'file':'Room-PBR.ashmesh','material':438,'bounds':[-16,-16,16,16],'cine_ray_group':True},{'file':'Emitters.ashmesh','material':436,'bounds':[-16,-16,16,16],'cine_ray_group':True}]
base={'origin':[-32,-32],'step':[64,64],'shape':[2,2],'heights':[-4.]*4,'water':[220,220,221,221,-10],'world_walk':False,'actor_position':[0,0,0],'prop_file':'Proxy.ashmesh','layers':layers,'daylight':{'weather':'clear','hour':22,'dir':[0.,1.,0.],'dir_col':[.4,.5,.7],'sky_col':[.05,.06,.085],'dir_strength':.01,'ambient':.05,'cloud_cover':0.0,'exposure_ev':0.0},'authored_camera':{'basis':[[0.,1.35,-3.5],[-1.,0.,0.],up,forward],'focal':2.5,'near':.025,'far':100.,'start_seconds':0.,'playback_rate':0}}
dump(a/'CineRoom.scene.json',base)
dump(p/'ProjectSettings'/'Project.json',{'format_version':1,'name':'CINE offscreen emission and occlusion test','start_scene':'Assets/CineRoom.scene.json','window_size':[1280,720],'surface_quality':'standard','max_fps':60})
print('QA room: 2 emissive panels, no local lights, 2 blockers, 28 triangles of PBR and 4 emissive')
