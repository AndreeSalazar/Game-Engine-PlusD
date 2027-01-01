"""CPU-only reference audit. Synthetic resampling is not a GPU benchmark
or a certificate of temporal stability. Original captures remain unchanged.
"""
import argparse
import json
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont


def rgb(path):
    return np.asarray(Image.open(path).convert("RGB"))


def to_linear(a):
    x=a.astype(np.float32)/255.0
    return np.where(x<=0.04045,x/12.92,((x+0.055)/1.055)**2.4)


def to_srgb(a):
    a=np.clip(a,0,1)
    x=np.where(a<=0.0031308,12.92*a,1.055*a**(1/2.4)-0.055)
    return np.rint(x*255).astype(np.uint8)


def resize_linear(a,size,filter):
    return np.stack([np.asarray(Image.fromarray(a[:,:,c]).resize(size,filter))
                     for c in range(3)],axis=2)


def metrics(a,b):
    d=np.abs(a.astype(np.int16)-b.astype(np.int16))
    m=d.max(axis=2)
    return dict(exact=float(np.mean(m==0)),within2=float(np.mean(m<=2)),
                mae=float(d.mean()),p99=float(np.quantile(m,0.99)),maximum=int(m.max()))


def main():
    p=argparse.ArgumentParser()
    p.add_argument("reference",type=Path,help="Native 4K/8K fixed-frame capture")
    p.add_argument("out",type=Path)
    p.add_argument("--width",type=int,default=1920)
    p.add_argument("--height",type=int,default=1080)
    p.add_argument("--native",type=Path)
    p.add_argument("--actual",action="append",default=[],help="LABEL=actual_capture.png")
    args=p.parse_args()
    assert 320<=args.width<=3840 and 240<=args.height<=2160
    if args.out.exists():
        raise SystemExit("choose a new evidence directory; refusing overwrite")
    args.out.mkdir(parents=True)
    ref=rgb(args.reference)
    size=(args.width,args.height)
    if ref.shape[1]<size[0] or ref.shape[0]<size[1]:
        raise SystemExit("reference must be at least output resolution")
    reference_lin=resize_linear(to_linear(ref),size,Image.Resampling.BOX)
    ideal=to_srgb(reference_lin)
    Image.fromarray(ideal).save(args.out/"Supersampled-master.png")
    tr=32;tiles=np.zeros(((size[1]+tr-1)//tr,(size[0]+tr-1)//tr),np.uint8)
    # IDs: 0 native, 1 900, 2 720, 3 480, 4 240.
    # This still-image color map does not replace runtime native geometry guides.
    tier_rules=[(4,2/9,6,1),(3,4/9,15,2),(2,2/3,46,2),(1,5/6,89,2)]
    report={"reference_size":[int(ref.shape[1]),int(ref.shape[0])],
            "output_size":list(size),"tile":tr,
            "qualification":"synthetic image-space potential only; no native temporal/geometry certificate",
            "actual":{},"synthetic":{}}
    if args.native:
        n=rgb(args.native)
        if n.shape!=ideal.shape: raise SystemExit("native output size mismatch")
        report["native_vs_master"]=metrics(ideal,n)
    for entry in args.actual:
        name,path=entry.split("=",1);b=rgb(Path(path))
        if b.shape!=ideal.shape:raise SystemExit("actual output size mismatch")
        report["actual"][name]={"against_master":metrics(ideal,b)}
        if args.native:report["actual"][name]["against_native"]=metrics(n,b)
    for tier,r,span,limit in tier_rules:
        low=(round(size[0]*r),round(size[1]*r))
        rough=resize_linear(reference_lin,low,Image.Resampling.BOX)
        recon=to_srgb(resize_linear(rough,size,Image.Resampling.BILINEAR))
        report["synthetic"][str(tier)]={"source_size":list(low),"against_master":metrics(ideal,recon)}
        delta=np.abs(ideal.astype(np.int16)-recon.astype(np.int16)).max(axis=2)
        for y in range(tiles.shape[0]):
            for x in range(tiles.shape[1]):
                if tiles[y,x]: continue
                sy=slice(y*tr,min((y+1)*tr,size[1]));sx=slice(x*tr,min((x+1)*tr,size[0]))
                patch=ideal[sy,sx].astype(np.int16)
                # Preserve high-contrast edges, small bright sources and detail.
                if int(np.ptp(patch,axis=(0,1)).max())<=span and int(delta[sy,sx].max())<=limit:
                    tiles[y,x]=tier
    ids,counts=np.unique(tiles,return_counts=True)
    report["tile_counts"]={str(int(i)):int(n) for i,n in zip(ids,counts)}
    report["total_tiles"]=int(tiles.size)
    # Use exact pixel area rather than counting partial border tiles as full.
    full=np.repeat(np.repeat(tiles,tr,axis=0),tr,axis=1)[:size[1],:size[0]]
    report["pixel_counts"]={str(i):int(np.count_nonzero(full==i)) for i in range(5)}
    palette=np.array([[35,43,58],[80,125,222],[36,195,170],[235,178,58],[224,81,113]],np.float32)
    map_image=np.rint(ideal.astype(np.float32)*0.55+palette[full]*0.45).astype(np.uint8)
    output=Image.new("RGB",(size[0],size[1]+90),(20,25,35))
    output.paste(Image.fromarray(map_image),(0,90))
    draw=ImageDraw.Draw(output)
    labels=["Native / insuficiente","900p potencial","720p potencial","480p potencial","240p potencial"]
    font=ImageFont.load_default()
    for i,(color,label) in enumerate(zip(palette,labels)):
        x=20+i*max(1,size[0]//5)
        draw.rectangle((x,12,x+22,34),fill=tuple(int(v) for v in color))
        draw.text((x+27,15),label,fill="white",font=font)
    draw.text((20,58),"Clasificación CPU de una referencia fija; no representa selección GPU en vivo.",fill="white",font=font)
    output.save(args.out/"Escalas-Pixeles-potencial.png")
    (args.out/"reference-report.json").write_text(json.dumps(report,indent=2),encoding="utf-8")
    print(json.dumps(report,indent=2))

if __name__=="__main__":
    main()
