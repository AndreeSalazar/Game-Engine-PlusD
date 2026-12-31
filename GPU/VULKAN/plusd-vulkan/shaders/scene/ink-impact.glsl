// A single advancing print on live display color. No history, feedback or camera cut.
float inkSeed(vec2 p) {
    vec3 v=fract(p.xyx*vec3(.1031,.1030,.0973));
    v+=dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
vec3 inkImpact(vec3 src,vec2 pixel,vec2 size,float t){
    vec2 uv=pixel/size;
    vec2 p=(uv-vec2(.467,.31))*vec2(size.x/size.y,1.);
    float pressure=smoothstep(.0,.24,t)*(1.-smoothstep(.52,1.,t));
    float grain=inkSeed(floor(p*530.));
    float fleck=inkSeed(floor(p*166.));
    vec3 black=vec3(.005,.002,.011),paper=vec3(1.,.916,.751);
    vec3 pink=vec3(.94,.012,.53),red=vec3(.79,.014,.085);
    float l=dot(src,vec3(.27,.60,.13));
    float blood=smoothstep(.02,.15,src.r-max(src.b*.82,src.g));
    vec2 dots=fract(mat2(.8,.6,-.6,.8)*p*143.)-.5;
    float halftone=smoothstep(.28,.36,length(dots)+.38*l);
    float value=l+.085*(grain-.5)+.09*(halftone-.5);
    vec3 printColor=mix(black,vec3(.174,.112,.206),smoothstep(.03,.07,value));
    printColor=mix(printColor,mix(vec3(.39,.37,.46),paper,halftone),smoothstep(.184,.223,value));
    printColor=mix(printColor,paper,smoothstep(.51,.57,value));
    printColor=mix(printColor,mix(red,pink,smoothstep(.12,.32,l)),blood);
    printColor=mix(printColor,src,.21);
    // Torn lance-shaped strokes converge on a protected central ellipse.
    vec2 ray=p*vec2(.87,1.39);
    float r=length(ray);
    float a=atan(ray.y,ray.x+.00001);
    float turn=a*0.15915494+.5;
    float bend=.047*sin(a*3.+r*4.-t*1.8)+.017*r;
    float stripe=(turn+bend)*27.;
    float seed=inkSeed(vec2(floor(stripe),42.));
    float rough=.053*(grain-.5)+.066*(fleck-.5);
    float tip=.20+seed*.33+.48*(1.-pressure)+rough;
    float swipe=smoothstep(tip,tip+.27,r);
    float edge=abs(fract(stripe)-.5);
    float mask=smoothstep(.44,.72,r+rough+pressure*.1);
    float width=swipe*(.12+.45*seed);
    float ink=1.-smoothstep(width,width+.014,edge+.28*rough);
    vec3 brush=mix(black,pink,step(.57,seed));
    if(edge<width*.37 && seed<.29) brush=paper;
    if(edge<width*.12 && seed>.36) brush=black;
    vec3 c=mix(printColor,black,mask*.98);
    c=mix(c,brush,ink*swipe);
    // Broken fine speed lines, spatter and a dry diagonal slash.
    float line=fract((turn+.003*sin(r*8.+a))*126.);
    float dash=step(.945,line)*smoothstep(.25,.73,r+rough)*step(.3,fleck);
    c=mix(c,mix(paper,pink,step(.55,seed)),dash);
    float slash=abs(p.y+.39*p.x-.365-.11*p.x*p.x+.019*t);
    float drag=smoothstep(.18,.67,abs(p.x)+rough);
    c=mix(c,pink,(1.-smoothstep(.008,.018,slash+rough*.24))*drag);
    c=mix(c,paper,step(.975,fleck)*step(.28,grain)*smoothstep(.27,.62,r));
    // Retain contrast on the near player's silhouette.
    float keep=(1.-smoothstep(.07,.16,abs(p.x)))*smoothstep(.26,.41,p.y);
    c=mix(c,printColor,keep);
    return mix(src,c,pressure);
}
