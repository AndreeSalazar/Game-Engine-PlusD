// Repeating specular bands from the common prop atlas are intentionally not
// sampled on this larch. Coordinates are in the authored refuge, in metres.
vec2 slushOnBoards(vec3 p){
    vec4 bounds=probeData.refugeWetBounds;
    if(any(lessThan(p.xz,bounds.xy)) || any(greaterThan(p.xz,bounds.zw))) return vec2(0);
    vec2 mask=vec2(0);
    float pixel=max(length(dFdx(p.xz)),length(dFdy(p.xz)));
    for(int i=0;i<8;++i) {
        vec4 stamp=probeData.refugeWetFeet[i*2];
        if(stamp.z<0.001) continue;
        vec2 d=p.xz-stamp.xy;
        if(dot(d,d)>0.054) continue;
        vec4 style=probeData.refugeWetFeet[i*2+1];
        vec2 q=vec2(dot(d,vec2(style.y,-style.x)),dot(d,style.xy));
        q.x+=style.z*0.013*smoothstep(-0.05,0.14,q.y);
        float heel=length((q-vec2(0,-0.072))/vec2(0.069,0.090));
        float toe=length((q-vec2(0,0.055))/vec2(0.082,0.108));
        float r=min(heel,toe);
        float jag=groundNoise(p.xz*91.0)-0.5;
        float edge=1.0-smoothstep(0.78,1.11,r+jag*0.18);
        float bars=0.60+0.40*smoothstep(-0.28,0.43,cos(q.y*149.0+abs(q.x)*98.0));
        bars=mix(bars,0.80,smoothstep(0.004,0.023,pixel));
        float grain=smoothstep(0.20,0.68,groundNoise(p.xz*44.0+vec2(8.5,-7.2)));
        mask=max(mask,vec2(stamp.z*edge*bars,stamp.w*edge*bars*grain)*mix(0.83,1.12,style.w-0.55));
    }
    return clamp(mask,vec2(0),vec2(1));
}

// Filter procedural grain using its actual pixel footprint in noise-cell units.
// Below Nyquist, preserve detail; unresolved cells converge towards their mean.
float filteredWoodNoise(vec2 coordinate){
    float footprint=max(length(dFdx(coordinate)),length(dFdy(coordinate)));
    return mix(groundNoise(coordinate),0.5,smoothstep(0.45,1.7,footprint));
}

// Approximate a finite-width joint by box-filtering its coverage, rather than
// widening a black stripe as the board moves away or turns towards grazing.
float woodJoint(float phase,float pitch,float halfWidth,float footprint){
    float center=(fract(phase+0.5)-0.5)*pitch;
    float width=max(footprint,0.00001);
    float coverage=(clamp(center+0.5*width,-halfWidth,halfWidth)-
                    clamp(center-0.5*width,-halfWidth,halfWidth))/width;
    return mix(coverage,2.0*halfWidth/pitch,smoothstep(0.5*pitch,pitch,width));
}

vec3 shadeRefugeWood(vec3 p,vec3 n,vec3 local,vec3 view,vec3 sun,float direct,
                     out vec3 indirect,out vec3 localDirect) {
    bool floorBoard=n.y>0.94 && abs(local.y-0.5005)<0.016
                 && abs(local.x)<3.84 && abs(local.z)<2.44;
    bool horizontal=abs(n.y)>max(abs(n.x),abs(n.z));
    bool side=abs(n.x)>abs(n.z);
    float face=side?(n.x>0.0?0.0:3.0):(n.z>0.0?6.0:9.0);
    float along=side?local.z:local.x;
    float across=local.y;
    // Jambs are cut along the grain; horizontal cladding and rails are not.
    float windowDistance=min(abs(local.x+2.48),abs(local.x-2.93));
    float postDistance=min(windowDistance,abs(windowDistance-0.79));
    bool jamb=!horizontal && local.z>2.60 && local.y>1.49 && local.y<2.37 && postDistance<0.065;
    bool rail=!horizontal && local.z>2.60 && windowDistance<0.84 && abs(abs(local.y-1.94)-0.49)<0.055;
    bool trim=jamb || rail;
    // Undersides, treads and roof faces need a non-degenerate cut plane as well.
    if(horizontal){along=local.x;across=local.z;face=n.y>0.0?25.0:28.0;}
    if(jamb){along=local.y;across=local.x;face+=12.0;}
    else if(rail){face+=17.0;}

    vec2 q=vec2(along,across);
    float rowPitch=floorBoard?0.190:0.167;
    float rowCoord=(across-(floorBoard?2.475:0.4565))/rowPitch;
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
    float broad=filteredWoodNoise(vec2(along*1.25+10.0*choice,bentCross*32.0+seasoning*19.0));
    float fibre=filteredWoodNoise(vec2(along*7.1+seasoning*6.0,bentCross*143.0+choice*27.0));
    float pores=filteredWoodNoise(vec2(along*15.7+0.35*face,bentCross*226.0+seasoning*33.0));
    float wear=groundNoise(vec2(along*0.83+face*2.9,local.y*1.28+3.4));

    float dRow=min(fract(rowCoord),1.0-fract(rowCoord))*rowPitch;
    float rowJoint=woodJoint(rowCoord,rowPitch,0.0035,fwidth(across));
    float endJoint=woodJoint(shifted/span,span,0.0025,fwidth(along));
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
    vec2 boot=floorBoard?slushOnBoards(p):vec2(0.0);
    float wet=(1.0-exp(-4.7*boot.x))*(1.0-0.40*joint);
    float snow=clamp(boot.y*2.20,0.0,0.90);
    albedo*=1.0-wet*0.46;
    albedo=mix(albedo,vec3(0.41,0.49,0.56),snow);
    rough=mix(mix(rough,0.28,wet),0.94,snow);
    moisture=max(moisture,wet*0.95);
    if(floorBoard && refugeStudioReady()){
        vec2 lane=(p-probeData.refugeOriginLamp.xyz).xz-vec2(0.78,0.51);
        float wear=(1.0-smoothstep(0.28,1.0,length(lane/vec2(1.84,1.17))))*(0.61+0.39*boards);
        bool shaped=nievesPracticals();
        rough=mix(rough,shaped?0.36:0.24,wear*(shaped?0.74:0.79));
        moisture=max(moisture,wear*(shaped?0.63:0.83));
        albedo*=1.0-0.22*wear;
    }
    if(nievesPracticals() && local.z>2.615 && !floorBoard){
        // Selected board ends retain a warmer core. Cold grey fibres, damp streaks
        // and a thin worn shoulder make the seam read as a joint, not black ink.
        float streak=filteredWoodNoise(vec2(local.x*37.0+face,local.y*1.75+choice*6.2));
        float streakMask=smoothstep(0.61,0.84,streak)*(0.35+0.65*bottom)*resolved;
        float shoulder=(1.0-smoothstep(0.004,0.014,dRow))*smoothstep(0.001,0.005,dRow);
        shoulder*=resolved*float(!trim);
        float core=smoothstep(0.42,0.68,broad+0.17*boards);
        albedo*=mix(vec3(0.83,0.91,1.02),vec3(1.14,1.04,0.91),core);
        albedo=albedo*(1.0-0.44*streakMask)+albedo*0.17*shoulder;
        rough=mix(rough,0.62,0.72*streakMask+0.18*shoulder);
        moisture=max(moisture,0.63*streakMask);
    }
    vec3 skyTint=mix(vec3(0.26,0.30,0.37),vec3(0.46,0.51,0.59),0.5+0.5*n.y);
    indirect=albedo*skyTint*skyLight()*mix(1.0,0.50,refugeInterior(p));
    if(mod(probeData.winterMoonClock.w,8.0)>=4.0){
        vec3 q=p-probeData.refugeOriginLamp.xyz;
        float front=1.0-smoothstep(0.05,0.52,abs(q.z-2.66));
        float below=1.0-smoothstep(0.76,2.39,q.y);
        float pool=1.0-smoothstep(0.70,3.05,abs(q.x-0.98));
        // Diffuse return from the amber pool. Anchored, shaded by board seams.
        indirect+=albedo*vec3(0.32,0.13,0.043)*front*below*pool
                  *max(n.z,0.0)*(0.28+0.72*probeData.winterNight.x);
    }
    localDirect=sampleLocalLightsWithSpec(p,normalize(mix(n,shade,0.38)),view,albedo,rough,false,
                                        mix(0.085,0.26,moisture));
    float ndl=max(dot(shade,sun),0.0);
    float spec=0.22*min(dielectricSpec(shade,view,sun,rough),0.6);
    return indirect+(albedo+vec3(spec))*ndl*direct*keyLight()+localDirect;
}
