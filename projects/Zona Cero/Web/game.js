// Simulation has no DOM dependencies. Distances in metres, time in seconds.
function createGame(Z,port,sound=()=>{}){
  const {add,sub,mul,unit,rotate}=Z,{sin,cos,hypot,min,max}=Math;
  const s={}, keys=new Set();
  const clamp=(x,a,b)=>max(a,min(x,b));
  const dist=(a,b)=>hypot(a[0]-b[0],a[2]-b[2]);
  const dot=(a,b)=>a.reduce((n,v,i)=>n+v*b[i],0);
  const nearby=(x,z,r,y=0)=>port.obstacles.find(([a,b,c,d,h])=>y<h&&x>a-r&&x<c+r&&z>b-r&&z<d+r);
  function walls(origin,dir,range,pad=0){
    for(const [x,z,X,Y,h] of port.obstacles){
      const lo=[x-pad,-.5,z-pad],hi=[X+pad,h+pad,Y+pad];
      let a=0,b=range;
      for(let j=0;j<3;j++){
        const k=dir[j]||1e-9,u=(lo[j]-origin[j])/k,v=(hi[j]-origin[j])/k;
        a=max(a,min(u,v));b=min(b,max(u,v));
      }
      if(a<=b)range=a;
    }
    return range;
  }
  function spawn(){
    s.enemies=Z.waves[s.wave].map(([x,z,size=1],i)=>({
      pos:[x,0,z],size,hp:size>1?580:94,phase:i*9.83,angle:Math.PI,hit:0,
      speed:size>1?1.76:1.14+s.wave*.362+(i%4)*.185,attack:.7
    }));
    s.banner=1.9;s.delay=0;
  }
  function reset(){
    keys.clear();
    Object.assign(s,{mode:'ready',time:0,pos:[...Z.spawn],yaw:0,pitch:.055,walk:0,phase:0,vy:0,ground:true,
      wave:0,kills:0,ammo:30,hp:100,stamina:100,kits:2,aim:false,focus:0,fire:false,
      cooldown:0,reload:0,recoil:0,hurt:0,marker:0,critical:false,fx:[],flash:0,elapsed:0,
      exit:false,fallen:[],charge:0,pulse:0,grace:0,exhausted:false});
    spawn();
  }
  function camera(){
    const {yaw:a,pitch:b,focus:f}=s;
    const forward=[sin(a)*cos(b),-sin(b),-cos(a)*cos(b)],right=[cos(a),0,sin(a)];
    const up=Z.cross(right,forward);
    const anchor=add(s.pos,[0,1.716,0]),arm=add(mul(right,.67-f*.235),mul(forward,-2.62+f*1.36));
    const dir=unit(arm),eye=add(anchor,mul(dir,max(.04,walls(anchor,dir,hypot(...arm),.117)-.055)));
    eye[1]=max(.3,eye[1]);
    return {eye,right,up,forward,zoom:1.59+f*.52};
  }
  function burst(pos,count,c,power,size){
    for(let i=0;i<count;i++) s.fx.push({
      pos:[...pos],v:[Math.random()-.5,Math.random()*.75,Math.random()-.5].map(t=>t*power),
      life:.11+Math.random()*.21,size,c
    });
  }
  function reload(){
    if(!s.reload&&s.ammo<30){s.reload=1.47;sound('reload')}
  }
  function shoot(){
    if(s.cooldown>0||s.reload>0)return;
    if(!s.ammo){reload();return}
    s.ammo--;s.cooldown=.109;s.flash=.051;s.recoil=.086;sound('shot');
    const {eye,forward}=camera(),gun=add(s.pos,rotate([.196,1.431,-1.34],0,-s.yaw));
    const spread=(s.aim?.003:.011)*(s.walk+1);
    const ray=unit(add(forward,[Math.random()-.5,Math.random()-.5,Math.random()-.5].map(t=>t*spread)));
    let best=walls(eye,ray,52),target=null,head=false;
    for(const enemy of s.enemies){
      for(const [height,z,r,isHead] of [[1.582,-.356,.209,true],[1.21,-.069,.32,false],[.828,0,.29,false],[.394,0,.252,false]]){
        const center=add(enemy.pos,rotate([0,height*enemy.size,z*enemy.size],0,enemy.angle));
        const diff=sub(center,eye),along=dot(ray,diff);
        const discr=(r*enemy.size)**2-dot(diff,diff)+along*along;
        if(discr<0||along<0)continue;
        const t=along-Math.sqrt(discr);
        if(t<best){target=enemy;best=t;head=isHead}
      }
    }
    let impact=add(eye,mul(ray,best));
    // The reticle can clear a corner while the weapon is still behind it.
    const origin=add(s.pos,[0,1.438,0]),line=sub(impact,origin),len=hypot(...line);
    const obstruction=walls(origin,unit(line),len);
    if(obstruction<len-.02){target=null;impact=add(origin,mul(unit(line),obstruction))}
    burst(gun,3,0xffbd53,.26,.67);
    for(let i=0;i<6;i++)s.fx.push({pos:add(gun,mul(sub(impact,gun),.14+i*.12)),v:[0,0,0],life:.045,size:.087,c:0xffcc63});
    burst(impact,9,target?0xff3910:0xffb742,3,.18);
    if(target){
      target.hit=.12;target.hp-=head?110:35;s.marker=.132;s.critical=head;
      if(target.hp<=0){
        burst(impact,15,0xff5521,4,.26);s.kills++;sound('kill');
        s.fallen.push({...target,age:0});
        s.charge=min(4,s.charge+1);
        s.enemies.splice(s.enemies.indexOf(target),1);
        if(!s.enemies.length){
          if(s.wave+1===Z.waves.length){s.exit=true;sound('clear')}
          else s.delay=3;
        }
      }
    }
    if(!s.ammo)reload();
  }
  function action(code){
    if(s.mode!=='play')return;
    if(code==='KeyR')reload();
    if(code==='KeyQ'&&s.charge===4){
      s.charge=0;s.pulse=4;sound('pulse');
      for(let i=0;i<90;i++){
        const a=2*Math.PI*i/90;
        s.fx.push({pos:add(s.pos,[0,.73,0]),v:[cos(a)*22,0,sin(a)*22],life:.42,size:.67,c:0x59ffea});
      }
    }
    if(code==='KeyF'&&s.hp<100&&s.kits){s.hp=min(100,s.hp+55);s.kits--;sound('kit')}
    if(code==='Space'&&s.ground&&s.stamina>=17){
      s.vy=7.32;s.stamina-=17;s.ground=false;sound('jump');
    }
  }
  function move(p,dx,dz,r,y=0){
    if(!nearby(p[0]+dx,p[2],r,y))p[0]+=dx;
    if(!nearby(p[0],p[2]+dz,r,y))p[2]+=dz;
  }
  // Rebuild a shared flow field only when the player's cell changes.
  const width=33,height=85,field=new Int16Array(width*height),queue=new Int16Array(field.length);
  const cell=p=>clamp(Math.round(p[0]*2)+16,0,32)+width*clamp(Math.round(p[2]*2)+42,0,84);
  const world=i=>[(i%width-16)*.5,0,(Math.floor(i/width)-42)*.5];
  const steps=[1,-1,width,-width];
  const blocked=Array.from(field,(_,i)=>{
    const [x,,z]=world(i);return !!nearby(x,z,.32);
  });
  let previous=-1;
  function path(){
    let goal=cell(s.pos);
    if(goal===previous)return;
    previous=goal;
    field.fill(32000);
    if(blocked[goal]){
      let best=Infinity;
      for(let i=0;i<field.length;i++)if(!blocked[i]&&dist(s.pos,world(i))<best){
        best=dist(s.pos,world(i));goal=i;
      }
    }
    queue[0]=goal;field[goal]=0;
    let end=1;
    for(let j=0;j<end;j++)for(const d of steps){
      const index=queue[j]+d;
      if(!blocked[index]&&field[index]===32000){
        field[index]=field[queue[j]]+1;queue[end++]=index;
      }
    }
  }
  function chase(e,dt){
    const distance=dist(s.pos,e.pos);
    const to=unit([s.pos[0]-e.pos[0],0,s.pos[2]-e.pos[2]]);
    let direction=to;
    const clear=walls(add(e.pos,[0,.54,0]),to,distance,.247)>=distance;
    if(!clear){
      let i=cell(e.pos);
      let next=i;
      for(const d of steps)if(field[i+d]<field[next])next=i+d;
      if(next!==i) direction=unit(sub(world(next),e.pos));
    }
    e.angle=Math.atan2(-direction[0],-direction[2]);e.phase+=dt*e.speed*4.9;
    e.attack-=dt;e.hit=max(0,e.hit-dt);
    const reach=.93*e.size;
    if(distance>reach||!clear){
      let push=[0,0,0];
      for(const other of s.enemies)if(other!==e){
        const space=dist(e.pos,other.pos);
        if(space<.65)push=add(push,mul(unit(sub(e.pos,other.pos)),(.65-space)*1.9));
      }
      const [x,,z]=mul(add(direction,push),dt*e.speed*(e.hit>0?.34:1));
      move(e.pos,x,z,.235);
    }else if(e.attack<=0&&s.pos[1]<1.16&&s.grace<=0){
      e.attack=1.12;s.grace=.45;s.hurt=.49;s.hp=max(0,s.hp-(e.size>1?32:14));sound('hurt');
      if(!s.hp)s.mode='dead';
    }
  }
  function update(dt){
    if(s.mode==='pause'||s.mode==='dead'||s.mode==='won')return;
    s.time+=dt;
    if(s.mode==='ready'){
      for(const e of s.enemies)e.phase+=dt*.96;
      s.phase+=dt*1.8;return;
    }
    s.elapsed+=dt;
    for(const k of ['cooldown','marker','hurt','flash','banner','grace','pulse'])s[k]=max(0,s[k]-dt);
    s.recoil*=Math.exp(-25*dt);
    s.focus+=(Number(s.aim)-s.focus)*(1-Math.exp(-15*dt));
    if(s.reload>0){
      s.reload=max(0,s.reload-dt);if(!s.reload){s.ammo=30;sound('bolt')}
    }
    const axis=(a,b)=>Number(keys.has(a))-Number(keys.has(b));
    s.yaw+=axis('ArrowRight','ArrowLeft')*dt*1.72;
    s.pitch=clamp(s.pitch+axis('ArrowDown','ArrowUp')*dt*1.1,-.49,.78);
    const x=axis('KeyD','KeyA'),z=axis('KeyS','KeyW');
    const walking=!!(x||z);
    if(s.stamina===0)s.exhausted=true;
    if(s.stamina>=25)s.exhausted=false;
    const running=walking&&keys.has('ShiftLeft')&&!s.aim&&!s.exhausted;
    s.stamina=clamp(s.stamina+dt*(running?-17:13),0,100);
    const delta=mul(rotate(unit([x,0,z]),0,-s.yaw),dt*(running?6.65:s.aim?2.04:3.77));
    move(s.pos,delta[0],delta[2],.254,s.pos[1]);
    s.vy-=18.25*dt;s.pos[1]+=s.vy*dt;
    const floor=nearby(s.pos[0],s.pos[2],.254)?.[4]||0;
    s.ground=s.pos[1]<=floor;
    if(s.ground){s.vy=0;s.pos[1]=floor}
    s.walk+=(Number(walking)-s.walk)*(1-Math.exp(-16*dt));
    s.phase+=dt*(walking?(running?14:10):2);
    if(s.fire||keys.has('KeyE'))shoot();
    path(); for(const e of s.enemies)chase(e,s.pulse>0?dt*.18:dt);
    for(const e of s.fallen)e.age+=dt;
    s.fallen=s.fallen.filter(e=>e.age<2.6);
    if(s.delay>0){
      s.delay-=dt;if(s.delay<=0){s.wave++;spawn();sound('wave')}
    }
    if(s.exit&&dist(s.pos,Z.exit)<2){s.mode='won';sound('clear')}
    for(const f of s.fx){f.pos=add(f.pos,mul(f.v,dt));f.life-=dt;f.v[1]-=7*dt}
    s.fx=s.fx.filter(f=>f.life>0);
  }
  reset();
  return {s,keys,reset,action,camera,update,shoot};
}
if(typeof module!=='undefined') module.exports=createGame;
