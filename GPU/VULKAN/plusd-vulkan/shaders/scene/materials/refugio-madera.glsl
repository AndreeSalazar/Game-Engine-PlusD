// Repeating specular bands from the common prop atlas are intentionally not
// sampled on this larch. Coordinates are in the authored refuge, in metres.
vec3 shadeRefugeWood(vec3 p,vec3 n,vec3 local,vec3 view,vec3 sun,float direct,
                     out vec3 indirect,out vec3 localDirect) {
    bool side=abs(n.x)>abs(n.z);
    float face=side?(n.x>0.0?0.0:3.0):(n.z>0.0?6.0:9.0);
    float along=side?local.z:local.x;
    float across=local.y;
    // Jambs are cut along the grain; horizontal cladding and rails are not.
    float windowDistance=min(abs(local.x+2.48),abs(local.x-2.93));
    float postDistance=min(windowDistance,abs(windowDistance-0.79));
    bool jamb=local.z>2.60 && local.y>1.49 && local.y<2.37 && postDistance<0.065;
    bool rail=local.z>2.60 && windowDistance<0.84 && abs(abs(local.y-1.94)-0.49)<0.055;
    bool trim=jamb || rail;
    if(jamb){along=local.y;across=local.x;face+=12.0;}
    else if(rail){face+=17.0;}

    vec2 q=vec2(along,across);
    float rowPitch=0.167;
    float rowCoord=(across-0.4565)/rowPitch;
    float row=trim ? floor(across * 3.0+0.5) : floor(rowCoord);
    float choice=hash(vec2(row,face+53.3));
    float twist=hash(vec2(row+13.6,face));
    float span=mix(2.0,3.55,twist);
    float shifted=along+choice*span;
    float segment=trim ? 0.0 : floor(shifted/span);
    vec2 id=vec2(row+53.0*face,segment+9.7);
    float boards=hash(id);
    float seasoning=hash(id+vec2(19.3,2.7));

    // Sparse knots perturb the grain in the cut plane; no repeating tile-sized ridges.
    float knotX=span*(mix(0.26,0.74,hash(id+4.36)));
    float knotY=mix(-0.041,0.041,hash(id+vec2(6.7,8.3)));
    vec2 delta=vec2((fract(shifted/span)*span-knotX), (fract(rowCoord)-0.5)*rowPitch-knotY);
    float knotWidth=mix(0.020,0.043,seasoning);
    float k=length(vec2(delta.x/knotWidth,delta.y/knotWidth*1.28));
    float footprint=max(length(dFdx(q)),length(dFdy(q)));
    float resolved=1.0-smoothstep(0.010,0.045,footprint);
    float hasKnot=smoothstep(0.40,0.68,boards)*float(!trim);
    float knot=(1.0-smoothstep(0.51,1.08,k))*hasKnot*resolved;
    float bullseye=groundNoise(vec2(k*2.7,seasoning))*(1.0-smoothstep(1.2,3.9,k))*resolved*hasKnot;
    float weave=0.013*(groundNoise(vec2(along*1.8,choice*11.0))-0.5)
                +0.009*sin(along*4.3+choice*14.0);
    float bentCross=across+weave+0.029*hasKnot*delta.y/(0.022+length(delta))
                             *(1.0-smoothstep(0.012,0.17,length(delta)));
    float broad=groundNoise(vec2(along*1.25+10.0*choice,bentCross*32.0+seasoning*19.0));
    float fibre=groundNoise(vec2(along*7.1+seasoning*6.0,bentCross*143.0+choice*27.0));
    float pores=groundNoise(vec2(along*15.7+0.35*face,bentCross*226.0+seasoning*33.0));
    float wear=groundNoise(vec2(along*0.83+face*2.9,local.y*1.28+3.4));

    float dRow=min(fract(rowCoord),1.0-fract(rowCoord))*rowPitch;
    float dEnd=min(fract(shifted/span),1.0-fract(shifted/span))*span;
    float rowJoint=(1.0-smoothstep(0.0015,0.007+fwidth(across),dRow))
                   * (1.0-smoothstep(0.004,0.040,footprint));
    float endJoint=(1.0-smoothstep(0.001,0.004+fwidth(along),dEnd))
                   *(1.0-smoothstep(0.005,0.036,footprint));
    float joint=max(endJoint,rowJoint)*float(!trim);

    // Low boards are darkened by splash. Upper exposed boards keep a muted
    // patina, while sheltered portions retain more of the original larch hue.
    float bottom=(1.0-smoothstep(0.48,1.18,local.y))*(0.46+0.54*wear);
    float silver=clamp(0.12+0.52*seasoning+0.18*wear-0.33*bottom,0.0,0.78);
    vec3 base=tint*mix(0.70,1.13,boards);
    float luminance=dot(base,vec3(0.2126,0.7152,0.0722));
    vec3 patina=mix(base,luminance*vec3(1.04,1.00,0.95),silver);
    vec3 albedo=patina*(0.61+0.48*broad+0.19*fibre+0.10*pores);
    albedo*=1.0-0.39*knot-0.16*bullseye;
    albedo*=1.0-0.31*bottom-0.38*joint;

    float micro=0.0018*broad+0.0011*fibre+0.00045*pores-0.0012*knot;
    vec3 shade=detailNormal(n,micro,dFdx(p),dFdy(p));
    // The paint-free finish breaks the hot lobe from the practical lights.
    // Use a lightly perturbed normal for diffuse spill, not a deep comb of ribs.
    float moisture=bottom*(0.52+0.48*probeData.winterWeather.z);
    float rough=clamp(0.83+0.13*wear-0.09*moisture,0.78,0.98);
    vec3 skyTint=mix(vec3(0.26,0.30,0.37),vec3(0.46,0.51,0.59),0.5+0.5*n.y);
    indirect=albedo*skyTint*skyLight()*(1.0-0.18*joint)*mix(1.0,0.50,refugeInterior(p));
    localDirect=sampleLocalLightsWithSpec(p,normalize(mix(n,shade,0.38)),view,albedo,rough,false,
                                        mix(0.085,0.26,moisture));
    float ndl=max(dot(shade,sun),0.0);
    float spec=0.22*min(dielectricSpec(shade,view,sun,rough),0.6);
    return indirect+(albedo+vec3(spec))*ndl*direct*keyLight()+localDirect;
}
