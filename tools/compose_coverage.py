from PIL import Image
from array import array
from collections import Counter
import sys,json
from pathlib import Path
p=Path(sys.argv[1])
def read(scene,mode,suffix=''):
 img=Image.open(p/f'{scene}-{mode}{suffix}.png').convert('RGB')
 return img.size,img.tobytes()
results=[]
for s in sys.argv[2:]:
 (w,h),count=read(s,17)
 red,green,blue=count[0::3],count[1::3],count[2::3]
 assert all(x%15==0 and x<=240 for x in red) and set(green)<={0,255} and set(blue)<={0,255},(s,'invalid count image')
 per=bytearray(w*h);hist=array('I',[0])*(w*h)
 for mode in range(1,17):
  size,rgb=read(s,mode)
  assert size==(w,h)
  for i,(r,g,b) in enumerate(zip(rgb[0::3],rgb[1::3],rgb[2::3])):
   v=r+256*g+65536*b
   if v:
    assert v<=h*w,(s,mode,v)
    per[i]+=1;hist[v-1]+=1
 total=sum(hist);unique=sum(x!=0 for x in hist);freq=Counter(hist)
 repeat={}
 for k in (1,8,16,17):
  _,x=read(s,k);_,y=read(s,k,'-repeat')
  repeat[str(k)]=sum(a!=b or c!=d or e!=f for a,b,c,d,e,f in zip(x[0::3],y[0::3],x[1::3],y[1::3],x[2::3],y[2::3]))
 wrong=sum(x!=0 and green[i]==0 for i,x in enumerate(hist))
 wrong_flip=sum(x!=0 and green[(h-1-i//w)*w+i%w]==0 for i,x in enumerate(hist))
 result={'scene':s,'width':w,'height':h,'evaluations':total,'unique_observed':unique,'repeated':total-unique,'reuse_fraction':(total-unique)/max(1,total),'ratio':total/max(1,unique),'potential_global_eligible':green.count(255),'receivers':blue.count(255),'receivers_with_taps':sum(x!=0 for x in per),'count_mismatch_pixels':sum(a!=b//15 for a,b in zip(per,red)),'count_image_total':sum(red)//15,'source_outside_eligible':wrong,'source_outside_eligible_flipped':wrong_flip,'repeat_diff_pixels':repeat,'max_references':max(hist),'histogram_references':dict(sorted(freq.items()))}
 results.append(result);print(json.dumps(result,ensure_ascii=False),flush=True)
(p/'coverage.json').write_text(json.dumps(results,indent=2),encoding='utf8')
