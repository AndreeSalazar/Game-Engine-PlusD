import json, random
from pathlib import Path
rng=random.Random(2142);budget=.0015;early=late=0;max_delta=0.;worst=0.
for k in range(30000):
 reflectance=[rng.random()**(3 if k%4==0 else 1) for _ in range(3)];scale=(.55+.45*rng.random())*.25;bound=0.;full=[0.]*3;fast=[0.]*3
 for i in range(16):
  cap=1.65 if k%2 and i%9==0 else .85;support=rng.random();band=.48 if i<8 else .64
  receive=rng.random()**3;reach=rng.random();normal_len=rng.uniform(.7,1.1);water_len=rng.uniform(.99,1.01);facing=rng.random()*max(normal_len,water_len);visibility=rng.random()
  upper=cap*receive*facing*reach*support*band*max(reflectance)*scale
  early_upper=1.65*receive*1.001*max(normal_len,water_len)*reach*support*band*max(reflectance)*scale
  assert early_upper>=upper
  val=[rng.random()*cap*receive*facing*reach*support*band*visibility*r*scale for r in reflectance];full=[a+b for a,b in zip(full,val)]
  if bound+early_upper<=budget:bound+=early_upper;early+=1
  elif bound+upper<=budget:bound+=upper;late+=1
  else:fast=[a+b for a,b in zip(fast,val)]
 error=max(abs(a-b) for a,b in zip(full,fast));assert error<=bound+1e-12<=budget+1e-10;max_delta=max(max_delta,error);worst=max(worst,bound)
for flag in range(8):
 for night in [0.,.125,.25]:
  for mode in [0,1,2]:
   packed=flag+night+8*mode
   assert packed%8==flag+night and packed%1==night
r={'cases':30000,'samples':480000,'prefetch_rejected':early,'later_rejected':late,'worst_hdr_error':max_delta,'worst_bound':worst,'budget':budget,'flag_checks':72,'not_gpu_measurement':True}
(Path(__file__).parent/'GI-Bound-V2-Tests.json').write_text(json.dumps(r,indent=2));print(r)
