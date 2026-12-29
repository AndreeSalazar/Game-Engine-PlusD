import json, math, random
from pathlib import Path
rng=random.Random(2142);budget=.0015;total=30000;sum_skip=0;max_err=0.;worst_bound=0.
for k in range(total):
 # Geometry/BRDF upper bound mirrors the GLSL expression.
 refl=[rng.random() for _ in range(3)] if k%4 else [rng.random()*.04 for _ in range(3)]
 ao=rng.random();factor=(.55+.45*ao)*.25;bound=0.;full=[0.,0.,0.];fast=[0.,0.,0.]
 for i in range(16):
  cap=1.65 if k%2 and i%9==0 else .85;support=rng.random();band=.48 if i<8 else .64
  receive,facing,reach=(rng.random()**3,rng.random()**2,rng.random());visibility=rng.random()
  upper=cap*receive*facing*reach*support*band*max(refl)*factor;val=[rng.random()*cap*receive*facing*reach*support*band*visibility*ref*factor for ref in refl]
  full=[a+b for a,b in zip(full,val)]
  if bound+upper<=budget:
   bound+=upper;sum_skip+=1
  else:fast=[a+b for a,b in zip(fast,val)]
 error=max(abs(a-b) for a,b in zip(full,fast));assert error<=bound+1e-12<=budget+1e-10
 max_err=max(max_err,error);worst_bound=max(worst_bound,bound)
# Edge cases: flags preserve motion/debug/night vision encodings.
for legacy in range(8):
 for n in [0.,.125,.25]:
  packed=legacy+n+8
  assert packed%8==legacy+n and (packed%1)==n
r={'cases':total,'samples':total*16,'skipped':sum_skip,'skip_fraction_synthetic':sum_skip/(total*16),'worst_channel_delta':max_err,'max_discarded_bound':worst_bound,'budget_hdr':budget,'flag_checks':24,'not_gpu_measurement':True}
(Path(__file__).parent/'GI-Bound-Tests.json').write_text(json.dumps(r,indent=2))
print(r)
