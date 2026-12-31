
import pathlib,sys,json,math
d=pathlib.Path(sys.argv[1])
from wet_material_fixture import write_atlas
for variant in ('solid','hole','seam'):
 p=d/variant;a=p/'Assets';a.mkdir(parents=True);(p/'ProjectSettings').mkdir()
 palette=[{'rgb':[128,128,128],'wet':True,'atlas_tile':0},
          {'rgb':[128,128,128],'wet':True,'atlas_tile':1},
          {'rgb':[255,90,45],'glow':5.0},
          {'rgb':[70,160,220],'glow':4.0}]
 boxes=[[-128,-2,-128,128,0,128,1],
        [-24,16,-96,0,48,-94,3],
        [0,16,-96,24,48,-94,4]]
 if variant=='hole':boxes.append([-16,-2,-16,16,0,16,0])
 if variant=='seam':boxes.append([0,-2,-128,128,0,128,2])
 (a/'Surfaces.vxl').write_text(json.dumps({'version':1,'cell':0.125,'palette':palette,'boxes':boxes}))
 write_atlas(a/'Surfaces.color.rgba',[(128,128,128,255)]*4)
 write_atlas(a/'Surfaces.surface.rgba',[(128,128,38,0),(128,128,220,0),(128,128,128,0),(128,128,128,0)])
 q=math.radians(22);c=math.cos(q);s=math.sin(q)
 scene={'origin':[0,0],'shape':[65,65],'step':[2,2],'heights':[-2]*4225,
        'water':[-30,-30,-25,-25,-4],
        'props':{'source':'out of view placeholder','vertices':[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],'indices':[0,2,1],'placements':[]},
        'layers':[{'file':'Surfaces.vxl','material':437,'bounds':[-16,-16,16,16]}],
        'authored_camera':{'basis':[[0,2,9],[1,0,0],[0,c,-s],[0,-s,-c]],'focal':1.5,'near':.03,'far':150,'start_seconds':0.25,'playback_rate':0},
        'daylight':{'weather':'clear','hour':22,'dir':[0,1,0],'dir_col':[.4,.5,.7],'sky_col':[.08,.09,.12],'dir_strength':.03,'ambient':.12,'cloud_cover':0.0,'exposure_ev':0}}
 (a/'Sector.scene.json').write_text(json.dumps(scene))
 (p/'ProjectSettings'/'Project.json').write_text(json.dumps({'format_version':1,'name':'QA-RTLOD-World','start_scene':'Assets/Sector.scene.json','window_size':[1280,720],'surface_quality':'high','max_fps':60}))
 print(variant,p)
