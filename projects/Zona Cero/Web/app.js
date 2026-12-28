const $=id=>document.getElementById(id);
function launch(){
  const port=makePort(ZC),canvas=$('world'),draw=createView(canvas,port,ZC);
  let ctx,muted=false,noise;
  function unlock(){
    if(!window.AudioContext||muted)return;
    if(!ctx){
      ctx=new AudioContext();
      noise=ctx.createBuffer(1,ctx.sampleRate*.5,ctx.sampleRate);
      const samples=noise.getChannelData(0);
      for(let i=0;i<samples.length;i++)samples[i]=Math.random()*2-1;
    }
    if(ctx.state==='suspended')ctx.resume();
  }
  // Short filtered noise transients for the rifle, mechanism and impacts.
  function sound(type){
    if(!ctx||muted)return;
    function pulse(hz,len,volume,delay=0){
      const src=ctx.createBufferSource(),filter=ctx.createBiquadFilter(),gain=ctx.createGain();
      const start=ctx.currentTime+delay;
      src.buffer=noise;filter.type='lowpass';filter.frequency.value=hz;
      filter.frequency.exponentialRampToValueAtTime(90,start+len);
      gain.gain.setValueAtTime(volume,start);gain.gain.exponentialRampToValueAtTime(.0001,start+len);
      src.connect(filter).connect(gain).connect(ctx.destination);src.start(start);src.stop(start+len);
    }
    if(type==='shot'){pulse(8300,.091,.34);pulse(440,.32,1.11);pulse(1430,.19,.12,.085)}
    else if(type==='reload'||type==='bolt'){pulse(7450,.064,.21);pulse(2100,.129,.25,.085)}
    else if(type==='hurt'||type==='kill')pulse(680,.39,.9);
    else if(type==='pulse'){pulse(2300,.49,.46);pulse(560,.46,1,.15)}
    else pulse(1350,.35,.27);
  }
  const game=createGame(ZC,port,sound),{s,keys}=game;
  const menu=$('menu');
  function toggleAudio(){
    muted=!muted;$('mute').style.display=muted?'block':'none';
    $('audio').ariaLabel=muted?'Activar sonido':'Silenciar';unlock();
  }
  function enter(lock=true){
    unlock();
    menu.close();s.mode='play';$('start').hidden=true;
    if(lock&&canvas.requestPointerLock)canvas.requestPointerLock()?.catch(()=>{});
  }
  function showMenu(){
    keys.clear();s.aim=s.fire=false;
    document.exitPointerLock?.();
    $('title').textContent=({pause:'En pausa',dead:'Has caído',won:'Zona segura'})[s.mode];
    $('summary').textContent=s.mode==='pause'?'Sobrevive a tres oleadas y alcanza la puerta verde.':
      s.kills+' bajas  ·  '+Math.floor(s.elapsed)+' s  ·  Oleada '+(s.wave+1);
    $('resume').hidden=s.mode!=='pause';
    if(!menu.open)menu.showModal();
  }
  function pause(){
    if(s.mode==='play'||s.mode==='ready'){s.mode='pause';showMenu()}
  }
  $('restart').onclick=()=>{game.reset();enter()};
  $('resume').onclick=()=>enter();
  $('play').onclick=()=>enter();
  $('pause').onclick=pause;
  $('audio').onclick=toggleAudio;
  $('expand').onclick=()=>document.fullscreenElement?document.exitFullscreen():document.documentElement.requestFullscreen();
  menu.oncancel=e=>{e.preventDefault();if(s.mode==='pause')enter(false)};
  window.onblur=()=>{if(s.mode==='play')pause()};
  document.onpointerlockchange=()=>{if(!document.pointerLockElement&&s.mode==='play')pause()};
  canvas.oncontextmenu=e=>e.preventDefault();
  canvas.onmousedown=e=>{
    if(s.mode==='ready'){enter();return}
    if(s.mode!=='play')return;
    if(e.button===0){
      if(!document.pointerLockElement)canvas.requestPointerLock?.()?.catch(()=>{});
      s.fire=true;game.shoot();
    }
    if(e.button===2)s.aim=true;
  };
  window.onmouseup=e=>{if(!e.button)s.fire=false;if(e.button===2)s.aim=false};
  document.onmousemove=e=>{
    if(s.mode!=='play'||(!document.pointerLockElement&&!e.buttons))return;
    const k=s.aim?.00132:.00237;
    s.yaw+=e.movementX*k;s.pitch=Math.max(-.49,Math.min(.78,s.pitch+e.movementY*k));
  };
  window.onkeydown=e=>{
    const code=e.code;
    if(e.repeat)return;
    if(code==='KeyM'){toggleAudio();return}
    if(code==='KeyP'){if(s.mode==='pause')enter();else pause();return}
    if(menu.open)return;
    if(code==='Escape'){pause();return}
    if(s.mode==='ready'&&['KeyW','KeyA','KeyS','KeyD','KeyE','Enter'].includes(code))enter(false);
    if(s.mode!=='play')return;
    if(code==='Space'||code.startsWith('Arrow'))e.preventDefault();
    keys.add(code);game.action(code);
  };
  window.onkeyup=e=>keys.delete(e.code);
  const pad=n=>String(n).padStart(2,'0');
  function bars(id,n,total){
    const box=$(id);
    if(box.childElementCount!==total)box.innerHTML='<i></i>'.repeat(total);
    for(let i=0;i<total;i++)box.children[i].classList.toggle('off',i>=n);
  }
  function hud(cam){
    $('pulse').hidden=(!s.charge&&!s.pulse)||s.exit;
    $('pulse').classList.toggle('ready',s.charge===4||s.pulse>0);
    $('pulse').textContent=s.pulse>0?'PULSO ACTIVO  ·  '+s.pulse.toFixed(1)+' S':
      s.charge===4?'[ Q ]  RALENTIZAR HORDA':'PULSO  '+s.charge+' / 4';
    document.body.classList.toggle('boost',s.pulse>0);
    $('wave').textContent=s.exit?'EXTRACCIÓN':'OLEADA '+pad(s.wave+1)+' / 03';
    $('mission').textContent=s.exit?'Alcanza la puerta verde':s.delay>0?'Sector despejado':'Elimina a los infectados';
    bars('segments',s.enemies.length,ZC.waves[s.wave].length);bars('mag',s.ammo,30);
    $('hp').textContent=s.hp;$('kits').textContent=s.kits;$('kills').textContent=pad(s.kills);
    $('clip').textContent=pad(s.ammo);$('clip').style.color=s.ammo<8?'#ff7831':'';
    $('life').style.width=s.hp+'%';$('energy').style.width=s.stamina+'%';
    $('damage').style.opacity=s.hurt*1.55;
    $('hit').style.opacity=s.marker*10;$('hit').style.color=s.critical?'#ff612e':'#fff';
    $('reticle').style.transform='translate(-50%,-50%) scale('+(1-s.focus*.35+s.recoil*4+s.walk*.135)+')';
    let text='';
    if(s.exit)text='EXTRACCIÓN  ·  '+Math.ceil(Math.hypot(s.pos[0],s.pos[2]+19))+' M';
    else if(s.delay>0)text='PRÓXIMA OLEADA EN '+Math.ceil(s.delay);
    else if(s.reload>0)text='RECARGANDO  '+s.reload.toFixed(1)+' S';
    else if(s.hp<50&&s.kits)text='[ F ]  USAR BOTIQUÍN';
    else if(s.mode==='play'&&s.banner>0)text='OLEADA '+pad(s.wave+1);
    else if(s.mode==='play'){
      const targets=s.enemies.map(e=>ZC.sub(e.pos,s.pos)).sort((a,b)=>Math.hypot(...a)-Math.hypot(...b));
      if(targets.length){
        const [x,,z]=targets[0];
        if(x*cam.forward[0]+z*cam.forward[2]<Math.hypot(x,z)*.68)
          text=x*cam.right[0]+z*cam.right[2]>0?'INFECTADO  ❯':'❮  INFECTADO';
      }
    }
    $('notice').textContent=text;
  }
  let last=performance.now();
  function tick(now){
    let dt=Math.min(.1,(now-last)/1000);last=now;
    while(dt>0){const step=Math.min(dt,1/90);game.update(step);dt-=step}
    if((s.mode==='dead'||s.mode==='won')&&!menu.open)showMenu();
    const cam=game.camera();draw(s,cam);hud(cam);requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
}
try{launch()}catch(err){$('error').textContent=err.message;throw err}
