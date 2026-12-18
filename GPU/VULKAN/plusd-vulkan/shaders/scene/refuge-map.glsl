// Navigation card drawn in the existing composition pass. Glyphs are a 5x7 bit font.
const uvec2 mapGlyphs[33]=uvec2[](
    uvec2(2286031044u,3u),
    uvec2(3257287214u,7u),
    uvec2(3775349263u,3u),
    uvec2(0u,0u),
    uvec2(1663026734u,4u),
    uvec2(3809986095u,3u),
    uvec2(2182120510u,7u),
    uvec2(3810051631u,3u),
    uvec2(3256321087u,7u),
    uvec2(1108837439u,0u),
    uvec2(2736686142u,7u),
    uvec2(1663026737u,4u),
    uvec2(3359772831u,7u),
    uvec2(2458132764u,1u),
    uvec2(1381078321u,4u),
    uvec2(3255862305u,7u),
    uvec2(1662703473u,4u),
    uvec2(1939525233u,4u),
    uvec2(2736309806u,3u),
    uvec2(1108854319u,0u),
    uvec2(2472068654u,5u),
    uvec2(1381484079u,4u),
    uvec2(3775333438u,3u),
    uvec2(138547359u,1u),
    uvec2(2736309809u,3u),
    uvec2(353945137u,1u),
    uvec2(2002437681u,4u),
    uvec2(1654794801u,4u),
    uvec2(138553905u,1u),
    uvec2(3257016863u,7u),
    uvec2(1109533200u,0u),
    uvec2(138416256u,0u),
    uvec2(3270573192u,7u)
);
const int mapCaption[149]=int[](
    17,12,8,25,8,22,3,30,3,6,4,21,23,4,3,7,8,3,6,4,16,19,18,
    19,4,22,18,3,7,8,15,3,25,12,8,17,23,18,
    25,4,15,15,8,3,7,8,15,3,21,8,9,24,10,12,18,
    22,8,6,23,18,21,3,7,8,15,3,21,8,15,32,
    0,3,21,8,9,24,10,12,18,
    1,3,19,18,21,23,4,15,
    1,3,22,4,15,12,7,4,
    2,3,21,8,15,32,
    25,8,3,4,15,3,16,4,21,6,18,3,28,3,19,24,15,22,4,3,8,3,19,4,21,4,3,6,21,24,29,4,21,
    9,3,30,3,8,22,6,31,3,6,8,21,21,4,21
);
float mapLabel(vec2 p, vec2 origin, float scale, int first, int count) {
    vec2 q=(p-origin)/scale;
    if(q.x<0.0||q.y<0.0||q.x>=6.0*float(count)||q.y>=7.0) return 0.0;
    ivec2 cell=ivec2(q);
    int x=cell.x%6;
    if(x==5) return 0.0;
    int bit=cell.y*5+x;
    uvec2 g=mapGlyphs[mapCaption[first+cell.x/6]];
    return float(((bit<32?g.x:g.y)>>uint(bit%32))&1u);
}

float routeSegment(vec2 p,vec2 a,vec2 b) {
    vec2 d=b-a;
    float t=clamp(dot(p-a,d)/max(dot(d,d),0.001),0.0,1.0);
    return length(p-a-t*d);
}

vec3 routePanel(vec2 p,vec2 aWorld,vec2 bWorld,vec2 center,vec3 tintA,vec3 tintB) {
    vec2 delta=bWorld-aWorld;
    float zoom=min(8.0,186.0/max(length(delta),0.01));
    vec2 a=center-0.5*delta*zoom,b=center+0.5*delta*zoom;
    vec2 g=abs(mod(p-center+15.0,30.0)-15.0);
    float grid=1.0-smoothstep(0.4,1.5,min(g.x,g.y));
    vec3 color=mix(vec3(0.720,0.647,0.514),vec3(0.648,0.558,0.413),0.48*grid);
    vec2 ba=b-a;
    float along=dot(p-a,ba)/max(length(ba),1.0);
    float dash=1.0-smoothstep(8.5,11.0,mod(along,16.0));
    color=mix(color,vec3(0.078,0.145,0.134),dash*(1.0-smoothstep(2.1,3.7,routeSegment(p,a,b))));
    vec2 direction=ba/max(length(ba),1.0), tangent=vec2(direction.y,-direction.x);
    vec2 head=b-15.0*direction;
    vec2 back=head-12.0*direction;
    float arrow=min(routeSegment(p,head,back+tangent*7.0),routeSegment(p,head,back-tangent*7.0));
    color=mix(color,vec3(0.078,0.145,0.134),1.0-smoothstep(1.6,2.8,arrow));
    float da=length(p-a),db=length(p-b);
    color=mix(color,tintA,1.0-smoothstep(8.0,10.0,da));
    color=mix(color,tintB,1.0-smoothstep(8.0,10.0,db));
    return mix(color,vec3(0.90,0.83,0.68),1.0-smoothstep(2.7,3.7,min(da,db)));
}

vec3 composeRefugeMap(vec3 scene, vec2 pixel, vec2 outputSize) {
    float fit=min(outputSize.x/1130.0,outputSize.y/645.0);
    vec2 p=(pixel-0.5*outputSize)/fit+vec2(500,282);
    if(any(lessThan(p,vec2(0)))||any(greaterThan(p,vec2(1000,564)))) return scene*0.31;
    vec3 paper=vec3(0.77,0.688,0.529);
    vec3 ink=vec3(0.055,0.086,0.076),accent=vec3(0.48,0.105,0.035),portal=vec3(0.035,0.25,0.31);
    float edge=min(min(p.x,1000.0-p.x),min(p.y,564.0-p.y));
    paper=mix(paper,vec3(0.47,0.34,0.20),1.0-smoothstep(1.5,5.0,edge));
    float rules=min(abs(p.y-112.0),abs(p.y-470.0));
    if(p.x>48.0&&p.x<952.0) paper=mix(paper,ink,0.67*(1.0-smoothstep(0.4,1.5,rules)));
    if(p.y>=179.0&&p.y<=420.0) {
        if(p.x>=52.0&&p.x<=471.0)
            paper=routePanel(p,probeData.refugeRoute[0].xy,probeData.refugeRoute[0].zw,
                             vec2(261.5,299.5),accent,portal);
        if(p.x>=530.0&&p.x<=951.0)
            paper=routePanel(p,probeData.refugeRoute[0].zw,probeData.refugeRoute[1].xy,
                             vec2(740.5,299.5),portal,accent);
        if(p.x>480.0&&p.x<520.0) {
            float z=abs(mod(p.x-480.0,10.0)-5.0);
            paper=mix(paper,portal,(1.0-smoothstep(1.8,3.1,z))*(1.0-smoothstep(1.8,3.1,abs(p.y-300.0))));
        }
    }
    if((p.x>52.0&&p.x<63.0) && abs(p.y-439.5)<5.5) paper=accent;
    if((p.x>262.0&&p.x<273.0) && abs(p.y-439.5)<5.5) paper=portal;
    // Legend uses the same red (destination) / teal (portal) markers as the sketch.
    if(p.x>534.0&&p.x<545.0 && abs(p.y-439.5)<5.5) paper=portal;
    if(p.x>747.0&&p.x<758.0 && abs(p.y-439.5)<5.5) paper=accent;
    float letters=0.0;
    letters=max(letters,mapLabel(p,vec2(53,40),4.4,0,23));
    letters=max(letters,mapLabel(p,vec2(55,88),2.2,23,15));
    letters=max(letters,mapLabel(p,vec2(70,147),2.35,38,17));
    letters=max(letters,mapLabel(p,vec2(553,147),2.35,55,15));
    letters=max(letters,mapLabel(p,vec2(70,433),2.15,70,9));
    letters=max(letters,mapLabel(p,vec2(282,433),2.15,79,8));
    letters=max(letters,mapLabel(p,vec2(553,433),2.15,87,8));
    letters=max(letters,mapLabel(p,vec2(766,433),2.15,95,6));
    letters=max(letters,mapLabel(p,vec2(53,505),2.15,101,33));
    letters=max(letters,mapLabel(p,vec2(735,505),2.15,134,15));
    return mix(paper,ink,letters);
}
