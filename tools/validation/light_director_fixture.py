
from pathlib import Path
import sys,json,math
out=Path(sys.argv[1])
lights=[
 dict(position=[0,3,-3],radius=6,color=[1,.7,.3],lumens=1400),
 dict(position=[0,3,-7],radius=6,color=[.3,.55,1],lumens=1700),
 dict(position=[-14.5,2.5,-12],radius=6,color=[1,.1,.12],lumens=5000),
 dict(position=[14.5,2.5,-12],radius=6,color=[.1,.8,1],lumens=5000),
]+[dict(position=[90+i*8,3,-12],radius=4,color=[1,1,1],lumens=50000) for i in range(12)]
for mode in ('adaptive','reference','stress256'):
 d=out/mode;a=d/'Assets';a.mkdir(parents=True);(d/'ProjectSettings').mkdir()
 q=math.radians(9);c=math.cos(q);s=math.sin(q)
 scene=dict(origin=[0,0],shape=[65,65],step=[2,2],heights=[0.]*4225,
   water=[-45,-45,-40,-40,-4],
   props=dict(source='placeholder',vertices=[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],indices=[0,2,1],placements=[]),
   authored_camera=dict(basis=[[0.,3.,0.],[1.,0.,0.],[0.,c,-s],[0.,-s,-c]],focal=1.,near=.03,far=150.,start_seconds=.25,playback_rate=0),
   daylight=dict(weather='clear',hour=22,dir=[0,1,0],dir_col=[.4,.5,.7],sky_col=[.03,.035,.045],dir_strength=.01,ambient=.06,cloud_cover=0,exposure_ev=0))
 (a/'Sector.scene.json').write_text(json.dumps(scene))
 (a/'Sector.scene.lights.json').write_text(json.dumps(dict(version=1,selection='adaptive',lights=(lights if mode=='adaptive' else lights[:4]+[dict(position=[90+i*8,3,-12],radius=4,color=[1,1,1],lumens=50000) for i in range(252)])) if mode!='reference' else lights[:4]))
 (d/'ProjectSettings'/'Project.json').write_text(json.dumps(dict(format_version=1,name='QA Light Director',start_scene='Assets/Sector.scene.json',window_size=[1280,720],surface_quality='standard',max_fps=60)))
 print(mode,d)
