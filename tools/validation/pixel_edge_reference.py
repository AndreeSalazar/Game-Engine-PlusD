"""Deterministic coverage diagnostic, not a GPU or game benchmark.
Analytic shapes sampled at 900p-equivalent centers and 8x8 subpixels.
The candidate sees only low-resolution color and exact synthetic surface IDs.
"""
import argparse
import json
from pathlib import Path
import numpy as np

PALETTE = np.array([[.18,.24,.32],[.69,.73,.79],[.10,.13,.19],
                    [.05,.72,.86],[.80,.18,.25],[.86,.70,.18]], dtype=np.float64)


def scene(x, y, phase):
    x = x - phase
    ids = np.zeros(np.broadcast_shapes(x.shape, y.shape), dtype=np.int8)
    ids[(x > 32) & (x < 141) & (y > 25) & (y < 157)] = 1
    ids[(y > 24 + .56*(x-143)) & (y < 151) & (x > 143) & (x < 275)] = 2
    ids[((x-296)/38)**2 + ((y-93)/57)**2 < 1] = 4
    # Subpixel wire, diagonal wire, sign bars and narrow contrasting silhouette.
    ids[(abs(x-68.1) < .43) & (y > 8) & (y < 200)] = 3
    ids[(abs(y-(.42*x+12)) < .57) & (x > 10) & (x < 230)] = 3
    ids[(x > 281) & (x < 355) & (y > 158) & (y < 182)] = 1
    ids[(x > 284) & (x < 351) & (y > 161) & (y < 179) & ((x.astype(int) % 7) < 2)] = 5
    return ids


def reconstruct(ids, sw, sh, w, h, edge):
    xx, yy = np.meshgrid((np.arange(w)+.5)*sw/w-.5, (np.arange(h)+.5)*sh/h-.5)
    lx, ly = np.floor(xx).astype(int), np.floor(yy).astype(int)
    fx, fy = xx-lx, yy-ly
    near = ids[np.clip(np.floor(yy+.5).astype(int),0,sh-1),np.clip(np.floor(xx+.5).astype(int),0,sw-1)]
    g = [ids[np.clip(ly+j,0,sh-1), np.clip(lx+i,0,sw-1)] for j in range(2) for i in range(2)]
    c = [PALETTE[k] for k in g]
    weights = [(1-fx)*(1-fy),fx*(1-fy),(1-fx)*fy,fx*fy]
    weights = [v*(k==near) for v,k in zip(weights,g)]
    den = sum(weights)
    color = sum(v[...,None]*z for v,z in zip(weights,c))/np.maximum(den[...,None],1e-12)
    border = (lx>=0)&(ly>=0)&(lx+1<sw)&(ly+1<sh)
    v = border & (g[0]==g[2])&(g[1]==g[3])&(g[0]!=g[1])
    hmask = border & (g[0]==g[1])&(g[2]==g[3])&(g[0]!=g[2])
    mask = v ^ hmask
    # Exact IDs in this synthetic diagnostic imply internally constant colors.
    # Reject coherent low contrast as per shader.
    a, b = c[0], np.where(v[...,None],c[1],c[2])
    mask &= np.max(abs(a-b),axis=2)>.045
    t = np.clip((np.where(v,fx,fy)-.25)/.5,0,1)
    t = t*t*(3-2*t)
    blend=a*(1-t[...,None])+b*t[...,None]
    if edge:
        color=np.where(mask[...,None],blend,color)
    return color,mask


def run():
    w,h,sw,sh=384,216,320,180
    y,x=np.mgrid[:h,:w]
    ref_center=[]; ref_aa=[]; baseline=[]; candidate=[]; masks=[]; fine=[]
    for phase in np.linspace(0,1,8,endpoint=False):
        ly,lx=np.mgrid[:sh,:sw]
        ids=scene((lx+.5)*w/sw,(ly+.5)*h/sh,phase)
        center=scene(x+.5,y+.5,phase)
        samples=[scene(x+(i+.5)/8,y+(j+.5)/8,phase) for j in range(8) for i in range(8)]
        ref= sum(PALETTE[k] for k in samples)/64
        a,_=reconstruct(ids,sw,sh,w,h,False)
        b,mask=reconstruct(ids,sw,sh,w,h,True)
        ref_center.append(PALETTE[center]);ref_aa.append(ref);baseline.append(a);candidate.append(b);masks.append(mask)
        fine.append(np.any(np.isin(np.stack(samples),[3,5]),axis=0))
    a,b,r,n,m,f=map(np.asarray,(baseline,candidate,ref_aa,ref_center,masks,fine))
    edges=np.max(np.abs(r-n),axis=-1)>1e-7
    def mae(c,target,mask): return float(np.abs(c-target)[mask].mean())
    def row(mask):
        return {'pixels':int(mask.sum()),'baseline':mae(a,r,mask),'candidate':mae(b,r,mask)}
    allmask=np.ones_like(m)
    return {'fixture':[w,h,sw,sh,8],'sampled_subpixels':64,'frames':len(a),
        'all':row(allmask),'true_edge':row(edges),'fine_wire_sign':row(f),'selected':row(m),
        'temporal_delta_error_baseline':float(abs(np.diff(a,axis=0)-np.diff(r,axis=0)).mean()),
        'temporal_delta_error_candidate':float(abs(np.diff(b,axis=0)-np.diff(r,axis=0)).mean()),
        'native_center_mae':mae(n,r,allmask),'runtime_native_samples':False}

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--output',type=Path);args=parser.parse_args()
    result=run();raw=json.dumps(result,indent=2);print(raw)
    if args.output: args.output.write_text(raw+'\n',encoding='utf-8')
