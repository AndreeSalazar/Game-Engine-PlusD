function createView(canvas,port,Z){
  const gl=canvas.getContext('webgl2',{alpha:false,antialias:true,powerPreference:'high-performance'});
  if(!gl) throw Error('Activa WebGL 2 y la aceleración gráfica en el navegador.');
  const prefix='#version 300 es\nprecision highp float;\n';
  function program(vertex,fragment){
    const pr=gl.createProgram();
    for(const [type,src] of [[gl.VERTEX_SHADER,vertex],[gl.FRAGMENT_SHADER,fragment]]){
      const shader=gl.createShader(type);
      gl.shaderSource(shader,prefix+src);gl.compileShader(shader);
      if(!gl.getShaderParameter(shader,gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader));
      gl.attachShader(pr,shader);
    }
    gl.linkProgram(pr);
    if(!gl.getProgramParameter(pr,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(pr));
    const uniforms=new Map();
    return (name)=>{
      if(!name){gl.useProgram(pr);return}
      if(!uniforms.has(name)) uniforms.set(name,gl.getUniformLocation(pr,name));
      return uniforms.get(name);
    };
  }
  const camera=`
    uniform vec3 eye,right,up,forward;
    uniform vec2 focal;
    uniform float clock;
    vec4 project(vec3 p){
      vec3 d=p-eye;
      float z=dot(d,forward);
      return vec4(dot(d,right)*focal.x,dot(d,up)*focal.y,1.001*z-.1,z);
    }
    const vec3 sun=normalize(vec3(.305,.218,-1.));
    vec3 shadowPos(vec3 p){
      vec3 key=normalize(vec3(.25,.48,-1.));
      vec3 x=normalize(cross(key,vec3(0,1,0)));
      return vec3(dot(p,x)/22.,dot(p-vec3(0,4,0),cross(x,key))/15.,-dot(p,key)/55.);
    }`;
  const noise=`
    float hash(vec2 p){
      vec3 p3=fract(p.xyx*vec3(.1031,.1030,.0973));
      p3+=dot(p3,p3.yzx+33.33);
      return fract((p3.x+p3.y)*p3.z);
    }
    float noise(vec2 p){
      vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f);
      return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
    }
    float cloud(vec2 p){
      return noise(p)*.55+noise(p*2.1)*.26+noise(p*4.7)*.13+noise(p*10.)*.06;
    }`;
  const sky=program(`
    out vec2 uv;
    void main(){
      uv=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);
      gl_Position=vec4(uv,1.,1.);
    }`, camera+noise+`
    in vec2 uv;out vec4 result;
    void main(){
      vec3 d=normalize(forward+right*uv.x/focal.x+up*uv.y/focal.y);
      float h=max(.001,d.y),r=length(d-sun);
      vec3 base=mix(vec3(1.,.553,.28),vec3(.142,.258,.354),smoothstep(.03,.64,h));
      float f=cloud(d.xz*1.7/(h+.15)+vec2(clock*.014,0));
      base=mix(base,vec3(.123,.172,.213),smoothstep(.41,.72,f)*smoothstep(.02,.35,h)*.77);
      base+=vec3(1.,.51,.2)*(.53*exp(-3.7*r)+.6*exp(-13.*r)+1.5*(1.-smoothstep(.044,.046,r)));
      result=vec4(base,1.);
    }`);
  const vs=camera+`
    layout(location=0)in vec3 vertex;
    layout(location=1)in vec3 normal;
    layout(location=2)in vec3 color;
    layout(location=3)in float joint;
    layout(location=4)in float glow;
    uniform mat4 bones[7];
    uniform mat4 model;
    uniform bool depthOnly;
    out vec3 point,n,col;
    out float emission;
    void main(){
      mat4 m=model*bones[int(joint)];
      point=(m*vec4(vertex,1)).xyz;
      n=normalize(mat3(m)*normal);
      col=color;emission=glow;
      gl_Position=depthOnly?vec4(shadowPos(point),1.):project(point);
    }`;
  const main=program(vs,camera+noise+`
    in vec3 point,n,col;
    in float emission;
    uniform highp sampler2DShadow depth;
    uniform vec4 lights[12];
    uniform vec3 hero;
    uniform vec3 feet[8];
    uniform vec4 muzzle;
    uniform float hit;
    out vec4 result;
    float shadow(vec3 p){
      vec3 q=shadowPos(p+n*.018)*.5+.5;
      if(any(greaterThan(abs(q.xy-.5),vec2(.497)))) return 1.;
      float sum=0.;
      for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++)
        sum+=texture(depth,vec3(q.xy+vec2(i,j)*.00055,q.z-.00031));
      return sum/9.;
    }
    void main(){
      vec3 p=point,v=normalize(eye-p);
      float dist=distance(eye,p);
      vec2 uv=abs(n.y)>.6?p.xz:vec2(abs(n.z)>.65?p.x:p.z,p.y);
      float m=noise(uv*4.), grit=noise(uv*75.);
      float patches=cloud(uv*.88);
      float light=shadow(p);
      vec3 ambient=mix(vec3(.29,.395,.49),vec3(.73,.81,.887),.5+.5*n.y);
      float ndl=max(dot(n,sun),0.);
      vec3 key=vec3(1.335,.74,.36);
      vec3 c=col*(ambient+key*ndl*light)*(.73+.29*patches+.11*grit+.046*m);
      c+=key*pow(1.-max(dot(v,n),0.),4.)*.44*light*max(.0,dot(n,sun)+.35);
      vec3 delta=muzzle.xyz-p;
      c+=vec3(1.,.43,.12)*muzzle.w*(.2+max(0.,dot(n,normalize(delta))))/(.26+dot(delta,delta));
      if(p.y<.022 && n.y>.96){
        float wet=smoothstep(.42,.64,patches+m*.105);
        vec3 r=reflect(-v,normalize(n+vec3(grit-.5,0,m-.5)*.14));
        float stripe=pow(max(0.,dot(normalize(r.xz),normalize(sun.xz))),96.);
        c*=.69+.54*grit;
        c=mix(c,vec3(.27,.387,.457),wet*.59);
        c+=vec3(1.,.538,.205)*stripe*(.16+.56*wet)*(.29+.71*light);
        c*=1.-.72*exp(-5.7*dot(p.xz-hero.xz,p.xz-hero.xz));
        for(int i=0;i<8;i++){
          vec2 offset=p.xz-feet[i].xz;
          c*=1.-.74*exp(-4.2*dot(offset,offset));
        }
        for(int i=0;i<12;i++){
          vec3 d=lights[i].xyz-p;
          vec2 a=normalize(d.xz);
          float reflection=pow(max(0.,dot(a,normalize(r.xz))),206.)*wet;
          c+=vec3(1.,.19,.034)*lights[i].w*(1.85+reflection*13.)/(1.+dot(d,d));
        }
      }
      c+=col*emission+vec3(.93,.055,.015)*hit;
      float warm=pow(max(0.,dot(-v,sun)),6.);
      vec3 haze=mix(vec3(.488,.558,.59),vec3(1.,.513,.244),warm);
      float fog=1.-exp(-.017*dist-.00029*dist*dist);
      c=mix(c,haze,fog)+vec3(1.,.43,.14)*pow(warm,14.)*.15;
      result=vec4(c,1.);
    }`);
  const shadow=program(vs,'void main(){}');
  const sign=program(camera+`
    uniform vec3 center;
    uniform vec2 size;
    out vec2 uv;
    void main(){
      uv=vec2(gl_VertexID&1,gl_VertexID>>1);
      gl_Position=project(center+vec3((uv-vec2(.5))*vec2(1,-1)*size,0));
    }`,`in vec2 uv;uniform sampler2D panel;out vec4 result;
    void main(){result=texture(panel,uv);}`);
  const sprite=program(camera+`
    layout(location=0)in vec3 pos;
    layout(location=1)in vec4 tint;
    layout(location=2)in float size;
    out vec4 color;
    void main(){
      gl_Position=project(pos);
      gl_PointSize=clamp(size/gl_Position.w,1.,420.);
      color=tint;
    }`,`
    in vec4 color;out vec4 result;
    void main(){
      vec2 p=gl_PointCoord-.5;
      float d=length(p)*2.;
      float a=pow(max(0.,1.-d),3.);
      result=vec4(color.rgb,color.a*a);
    }`);
  function mesh(data,layout=[3,3,3,1,1]){
    const vao=gl.createVertexArray(),buffer=gl.createBuffer();
    gl.bindVertexArray(vao); gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
    gl.bufferData(gl.ARRAY_BUFFER,data,gl.STATIC_DRAW);
    const stride=layout.reduce((a,b)=>a+b);
    let pos=0;
    layout.forEach((size,i)=>{
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i,size,gl.FLOAT,false,stride*4,pos*4);pos+=size;
    });
    return {vao,buffer,length:data.length/stride};
  }
  const stage=mesh(port.mesh), soldier=mesh(Z.actor()), zombie=mesh(Z.actor(true));
  const particles=mesh(new Float32Array(0),[3,4,1]);
  const labels=port.signs.map(([x,y,z,w,h,text])=>{
    const sheet=document.createElement('canvas'); sheet.width=1024;sheet.height=192;
    const ctx=sheet.getContext('2d');
    ctx.fillStyle='#2d2d28';ctx.fillRect(0,0,1024,192);
    ctx.font='bold 94px Impact, sans-serif';ctx.textAlign='center';ctx.fillStyle='#ffbc62';
    ctx.fillText(text,512,131,966);
    ctx.fillStyle='#191c1f88';
    for(let i=0;i<1547;i++)ctx.fillRect((71*i)%1024,(i*13)%191,1+i%5,2);
    const texture=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,texture);
    gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,sheet);gl.generateMipmap(gl.TEXTURE_2D);
    return {texture,x,y,z,w,h};
  });
  const map=gl.createTexture(),fb=gl.createFramebuffer();
  gl.bindTexture(gl.TEXTURE_2D,map);
  gl.texStorage2D(gl.TEXTURE_2D,1,gl.DEPTH_COMPONENT24,2048,2048);
  for(const [k,v] of [[gl.TEXTURE_COMPARE_MODE,gl.COMPARE_REF_TO_TEXTURE],[gl.TEXTURE_MIN_FILTER,gl.LINEAR],[gl.TEXTURE_MAG_FILTER,gl.LINEAR]])
    gl.texParameteri(gl.TEXTURE_2D,k,v);
  gl.bindFramebuffer(gl.FRAMEBUFFER,fb);
  gl.framebufferTexture2D(gl.FRAMEBUFFER,gl.DEPTH_ATTACHMENT,gl.TEXTURE_2D,map,0);
  gl.drawBuffers([gl.NONE]);gl.readBuffer(gl.NONE);
  if(gl.checkFramebufferStatus(gl.FRAMEBUFFER)!==gl.FRAMEBUFFER_COMPLETE)throw Error('Error al crear las sombras.');
  const empty=Z.pose(0,0);
  function render(state,cam){
    const scale=Math.min(devicePixelRatio,1.5,1920/innerWidth);
    const W=Math.round(innerWidth*scale),H=Math.round(innerHeight*scale);
    if(W!==canvas.width||H!==canvas.height){canvas.width=W;canvas.height=H}
    function cameraUniforms(p){
      p();
      for(const k of ['eye','right','up','forward'])gl.uniform3fv(p(k),cam[k]);
      gl.uniform2f(p('focal'),cam.zoom*H/W,cam.zoom);
      gl.uniform1f(p('clock'),state.time);
    }
    function draw(p,obj,[x,y,z],yaw=0,s=1,bones=empty,hit=0,fall=0){
      const c=Math.cos(yaw)*s,t=Math.sin(yaw)*s,h=Math.sin(fall),k=Math.cos(fall);
      gl.uniformMatrix4fv(p('model'),false,[c,0,-t,0,t*h,s*k,c*h,0,t*k,-s*h,c*k,0,x,y,z,1]);
      gl.uniformMatrix4fv(p('bones'),false,bones);
      gl.uniform1f(p('hit'),hit);
      gl.bindVertexArray(obj.vao); gl.drawArrays(gl.TRIANGLES,0,obj.length);
    }
    function geometry(p){
      draw(p,stage,[0,0,0]);
      const reload=Math.sin(state.reload*Math.PI/1.47);
      const bones=Z.pose(state.phase,state.walk,false,state.recoil);
      // Rotate the gun and arms about the shoulder, leaving the legs grounded.
      if(reload>0||state.recoil>0){
        const a=state.recoil-.34*reload,c=Math.cos(a),t=Math.sin(a);
        for(const [i,y] of [[0,1.39],[5,1.38],[6,1.38]]){
          const offset=i*16;
          bones[offset+5]=bones[offset+10]=c;
          bones[offset+6]=t;bones[offset+9]=-t;
          bones[offset+13]=y*(1-c);bones[offset+14]=-y*t;
        }
      }
      draw(p,soldier,state.pos,-state.yaw,1,bones);
      for(const e of state.enemies){
        draw(p,zombie,e.pos,e.angle,e.size,Z.pose(e.phase,.77,true),e.hit*6);
      }
      for(const e of state.fallen){
        const f=Math.min(1,e.age*2.4);
        const pos=Z.add(e.pos,[0,f*.2*e.size-Math.max(0,e.age-1.8)*1.5,0]);
        draw(p,zombie,pos,e.angle,e.size,Z.pose(e.phase,.53,true),0,f*f*1.65);
      }
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER,fb);gl.viewport(0,0,2048,2048);
    gl.enable(gl.DEPTH_TEST);gl.clear(gl.DEPTH_BUFFER_BIT);
    shadow();gl.uniform1i(shadow('depthOnly'),1);geometry(shadow);
    gl.bindFramebuffer(gl.FRAMEBUFFER,null);gl.viewport(0,0,W,H);
    gl.clear(gl.DEPTH_BUFFER_BIT);gl.disable(gl.DEPTH_TEST);cameraUniforms(sky);
    gl.drawArrays(gl.TRIANGLES,0,3);gl.enable(gl.DEPTH_TEST);
    cameraUniforms(main);gl.bindTexture(gl.TEXTURE_2D,map);
    gl.uniform3fv(main('hero'),state.pos);
    const feet=Array.from({length:8},(_,i)=>state.enemies[i]?.pos||[99,0,99]);
    gl.uniform3fv(main('feet'),feet.flat());
    gl.uniform4f(main('muzzle'),...Z.add(state.pos,Z.rotate([.196,1.44,-1.34],0,-state.yaw)),state.flash*23);
    gl.uniform4fv(main('lights'),port.lights.slice(4,16).flatMap(([x,y,z,,s])=>[x,y,z,s*.29]));
    geometry(main);
    cameraUniforms(sign);
    for(const l of labels){
      gl.bindTexture(gl.TEXTURE_2D,l.texture);gl.uniform3f(sign('center'),l.x,l.y,l.z);
      gl.uniform2f(sign('size'),l.w,l.h);gl.drawArrays(gl.TRIANGLE_STRIP,0,4);
    }
    const data=[];
    function glow(x,y,z,c,size,opacity){
      data.push(x,y,z,(c>>16)/255,((c>>8)&255)/255,(c&255)/255,opacity,size*H*cam.zoom*.5);
    }
    for(const [x,y,z,c,s] of port.lights)glow(x,y,z+.14,c,s*2.44,.75+.14*Math.sin(state.time*6+x));
    for(const e of state.enemies){
      glow(...Z.add(e.pos,Z.rotate([0,1.56*e.size,-.514*e.size],0,e.angle)),0xff2000,.87*e.size,.87);
    }
    for(let i=0;i<220;i++){
      const t=i*91.45+state.time;
      glow(7.81*Math.sin(i*71+t*.066),.05+(t*.42)%7.7,20*Math.cos(43*i+t*.032),0xffb24d,i%4?.051:.124,.83);
    }
    for(const fx of state.fx)glow(...fx.pos,fx.c,fx.size,fx.life*6);
    cameraUniforms(sprite);
    gl.bindVertexArray(particles.vao);gl.bindBuffer(gl.ARRAY_BUFFER,particles.buffer);
    gl.bufferData(gl.ARRAY_BUFFER,new Float32Array(data),gl.DYNAMIC_DRAW);
    gl.enable(gl.BLEND);gl.blendFunc(gl.SRC_ALPHA,gl.ONE);
    gl.depthMask(false);gl.drawArrays(gl.POINTS,0,data.length/8);gl.depthMask(true);gl.disable(gl.BLEND);
  }
  return render;
}
