// Metre-scale weathering. All fields are fixed to the surface; view direction
// changes only the glaze/reflection ratio, not where the ice grows.
vec3 weatheredGlazing(vec3 p,vec2 uv,vec3 tint,float grazing){
    float edgeX=min(uv.x,1.0-uv.x);
    float edgeY=min(uv.y,1.0-uv.y);
    float edge=min(edgeX,edgeY);
    // Wind-packed frost climbs further from the bottom rail than from the top.
    float w=groundNoise(vec2(p.x*7.8,p.y*1.85));
    float fringe=groundNoise(p.xy*vec2(22.0,6.0)+3.7);
    float grain=groundNoise(p.xy*vec2(73.0,61.0)-7.2);
    float antialias=1.0-smoothstep(0.47,1.07,length(fwidth(p.xy))*62.0);
    float grew=0.063+0.11*w+0.064*fringe+0.068*(1.0-uv.y);
    float ice=1.0-smoothstep(grew*0.43,grew,edge+0.044*(grain-0.5)*antialias);
    float rim=1.0-smoothstep(0.003,0.019+fwidth(edge),edge);
    float folds=0.5+0.5*sin(uv.x*19.6+0.56+0.61*w);
    float shade=smoothstep(0.22,0.82,folds*0.64+0.36*w);
    vec2 q=(uv-vec2(0.46,0.37))*vec2(1.02,1.45);
    float transmitted=0.57+0.52*exp(-4.1*dot(q,q))+0.15*shade;
    // Colder opaque crystals scatter a little room light, not flat blue paint.
    vec3 behind=tint*transmitted*(1.0-0.33*grazing)*(1.0-0.13*nievesStormArt());
    vec3 sky=vec3(0.12,0.19,0.28)*(0.17+0.65*grazing);
    vec3 crystals=(sky+vec3(0.092,0.080,0.061)+behind*0.24)
                   *(0.81+0.35*fringe+0.19*grain*antialias);
    return mix(behind+sky*0.37,crystals,0.94*ice)*(1.0-0.62*rim);
}

// Keep the fine powder resolvable in close shots; beyond its pixel footprint
// only the existing broad drifts and the scene material remain.
float shelteredPowder(vec3 p,vec2 q,vec3 n,float grain){
    float footprint=max(length(dFdx(p)),length(dFdy(p)));
    float close=1.0-smoothstep(0.010,0.036,footprint);
    float pack=smoothstep(0.19,0.86,n.y);
    float lumps=groundNoise(q*13.5+p.y*vec2(4.1,-5.9));
    return close*pack*(0.0030*lumps+0.0021*grain);
}

// Powder-coated steel has sparse exposed edges; the broad painted face stays
// rough and doesn't mirror the lamp. Suppress subpixel nicks in a long shot.
vec2 beaconEnamel(vec3 p,vec3 n,vec2 uv,float wear){
    vec2 border=min(uv,1.0-uv);
    float edge=min(border.x,border.y);
    float footprint=max(length(dFdx(p)),length(dFdy(p)));
    float resolved=1.0-smoothstep(0.006,0.026,footprint);
    float d=groundNoise(p.xz*83.0+p.y*vec2(91.0,-73.0));
    float chipped=(1.0-smoothstep(0.012,0.092,edge))*smoothstep(0.44,0.80,d)*resolved;
    float bevel=1.0-pow(max(abs(n.x),max(abs(n.y),abs(n.z))),3.0);
    float metal=clamp(chipped*0.68+bevel*(0.36+0.32*wear),0.0,0.82);
    return vec2(metal,mix(0.86,0.42,metal));
}

vec3 weatheredDoor(vec3 p,vec3 rest,vec3 n,vec3 view,vec3 sun,float direct,vec3 base,
                   out vec3 indirect,out vec3 localDirect){
    // Rest-space staves stay on the panel as it swings. The forged hardware
    // is neutral in the authored material, unlike the red-brown larch.
    bool iron=base.g>0.76*base.r;
    float rough=0.83;
    if(iron){
        float pitting=groundNoise(rest.xy*vec2(87.0,108.0));
        float patina=groundNoise(rest.zy*19.0);
        base*=mix(vec3(0.66,0.76,0.96),vec3(1.04,0.94,0.79),patina)*(0.83+0.30*pitting);
        rough=mix(0.46,0.73,pitting);
    }else{
        float u=(rest.x-0.23)/0.208;
        float plank=floor(u);
        float dye=groundNoise(vec2(plank*5.3,71.4));
        float seam=min(fract(u),1.0-fract(u))*0.208;
        float gap=(1.0-smoothstep(0.001,0.004+fwidth(rest.x),seam))*smoothstep(0.53,0.88,abs(n.z)+abs(n.x));
        float warp=0.009*groundNoise(rest.xy*vec2(3.4,1.9));
        vec2 q=rest.xy+vec2(warp,dye*2.7);
        float rings=groundNoise(q*vec2(83.0,4.2));
        float fibres=groundNoise(q*vec2(165.0,11.0));
        float wear=smoothstep(0.34,0.83,groundNoise(rest.xy*vec2(11.0,3.4)));
        float resolved=1.0-smoothstep(0.006,0.028,length(fwidth(rest.xy)));
        float damping=(1.0-smoothstep(0.56,1.17,rest.y))*(0.40+0.60*wear);
        base*=mix(0.70,1.21,dye)*(0.80+0.34*rings+0.16*fibres*resolved);
        base*=1.0-0.58*gap-0.35*damping;
        base=mix(base,base*vec3(1.16,1.08,0.94),wear*0.58);
        float height=(0.0015*rings+0.0006*fibres-0.0019*gap)*resolved;
        n=normalize(mix(n,detailNormal(n,height,dFdx(p),dFdy(p)),0.63));
        rough=mix(0.90,0.64,0.77*damping+0.21*wear);
    }
    indirect=base*skyLight()*mix(0.22,0.46,0.5+0.5*n.y)*mix(1.0,0.53,refugeInterior(p));
    localDirect=sampleLocalLightsWithSpec(p,n,view,base,rough,false,iron?0.70:0.18);
    float highlight=min(dielectricSpec(n,view,sun,rough),0.8)*(iron?0.64:0.17);
    return indirect+(base+vec3(highlight))*max(dot(n,sun),0.0)*direct*keyLight()+localDirect;
}
