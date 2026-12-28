// Deterministic set dressing. All collision boxes use [minX,minZ,maxX,maxZ,height].
function makePort(Z){
  const {builder,steel,black,ochre,red}=Z, {sin,cos,PI}=Math;
  const m=builder(), b=m.part, rod=m.rod, obstacles=[], lights=[], signs=[];
  let seed=1708;
  const rnd=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296);
  const concrete=0x85837a, yellow=0xffb32d, rust=0x91442a, ivory=0xd1c5aa;
  function block(x,z,w,d,h){
    obstacles.push([x-w/2,z-d/2,x+w/2,z+d/2,h]);
  }
  function lamp(x,y,z,c,size){
    lights.push([x,y,z,c,size]);
    b(x,y,z,.21,.19,.21,c,0,0,0,8,1,2);
  }
  function barricade(x,z){
    block(x,z,2.88,.7,1.04);
    b(x,.24,z,2.9,.47,.75,concrete);
    b(x,.54,z,2.85,.26,.69,concrete,0,0,0,4,.88);
    b(x,.818,z,2.51,.44,.44,0x474841);
    for(const s of [-1,1]){
      b(x,.815,z+s*.226,2.47,.339,.04,black);
      for(let i=-3;i<=3;i++)b(x+i*.327,.816,z+s*.254,.162,.357,.016,yellow,0,0,-.45);
      b(x+s*1.14,.229,z,.132,.13,.77,black);
    }
    lamp(x+1,1.137,z,0xff430d,.79);
  }
  function container(x,y,z,c){
    if(y===0) block(x,z,2.59,6,2.68);
    b(x,y+1.31,z,2.51,2.62,5.99,c);
    for(const s of [-1,1]){
      for(let i=0;i<18;i++) b(x+s*1.251,y+1.31,z-2.79+i*.33,.089,2.46,.153,c);
      for(const h of [.072,2.557]) b(x+s*1.26,y+h,z,.071,.131,6.03,steel);
      b(x+s*.62,y+1.304,z+3,.018,2.46,.049,black);
      for(const k of [.292,.967]) b(x+s*k,y+1.307,z+3.042,.045,2.456,.043,concrete);
      for(const k of [.33,2.31]) b(x+s*1.19,y+k,z+3.03,.13,.227,.06,ivory);
    }
    b(x,y+1.31,z+3,.038,2.62,.048,black);
    b(x-.64,y+1.74,z+3.04,.429,.282,.017,ochre);
  }
  function van(x,z,c){
    block(x,z,2.31,4.97,2.36);
    b(x,.84,z,2.21,.99,4.92,c);
    b(x,1.84,z-.74,2.21,1.18,3.443,c);
    b(x,1.75,z+1.365,2.132,.94,1.41,0x25363b,0,0,0,4,.887);
    b(x,2.242,z+1.235,1.98,.096,1.41,c);
    b(x,1.328,z+2.19,2.19,.134,.55,c,.095);
    b(x,.93,z+2.47,1.311,.45,.04,black);
    b(x,.477,z+2.51,2.36,.258,.176,steel);
    for(let i=0;i<4;i++) b(x,.76+i*.102,z+2.493,1.288,.029,.037,concrete);
    for(const s of [-1,1]){
      b(x+s*.856,1.009,z+2.472,.363,.235,.034,0xffd191,0,0,0,4,1,s>0?1.1:0);
      b(x+s*1.105,1.188,z,.022,.281,4.75,rust);
      b(x+s*1.18,1.68,z+1.723,.19,.251,.149,black);
      for(const t of [-1,1]){
        rod([x+s*.84,.448,z+t*1.59],[x+s*1.181,.448,z+t*1.59],.88,black,12);
        rod([x+s*.99,.448,z+t*1.59],[x+s*1.19,.448,z+t*1.59],.51,steel,10);
      }
      lamp(x+s*.51,2.532,z+.429,0xff2810,1.57);
    }
  }
  function cable(a,c,slack,r=.034){
    let prev=a;
    for(let i=1;i<=14;i++){
      const t=i/14, next=a.map((v,j)=>v+(c[j]-v)*t-(j===1?4*t*(1-t)*slack:0));
      rod(prev,next,r,black,4);prev=next;
    }
  }
  // Wet road and painted markings.
  b(0,-.119,0,55,.23,61,0x474747);
  for(const s of [-1,1]){
    block(s*8.34,0,.64,44,5);
    b(s*8.55,1.77,0,.97,3.54,46,concrete);
    b(s*7.77,.066,0,.45,.132,43,concrete);
    for(let i=0;i<21;i++){
      const z=i*2-20;
      b(s*3.3,.005,z,.092,.008,1.94,0xcaa858);
      b(s*.084,.005,z,.068,.008,1.18,ivory);
      b(s*8.01,1.78,z,.17,3.69,.161,steel);
      b(s*8.01,3.84,z,.062,1.19,.062,black);
    }
    for(let j=0;j<3;j++) rod([s*8,3.8+j*.257,-22],[s*8,3.8+j*.257,22],.037,black);
    for(let i=0;i<6;i++){
      const x=s*(11+rnd()*2),z=-21+i*8,h=6+rnd()*7;
      b(x,h/2,z,5.2,h,7.9,[0x65615b,0x725043,0x424c4e][i%3]);
      b(x,h,z,5.6,.32,8,steel);
      for(let j=0;j<4;j++)for(let k=0;k<3;k++){
        const lit=rnd()<.17;
        b(x-s*2.61,h-1.39-j*2.4,z-2.51+k*2.45,.03,1.29,1.868,lit?0xdf8746:0x202c30,0,0,0,4,1,lit?.54:0);
        b(x-s*2.65,h-1.39-j*2.4,z-2.51+k*2.45,.04,1.3,.086,steel);
      }
      b(x,h+.65,z,2,1.28,3,steel);
    }
    for(const z of [-15,-2,11]){
      const x=s*7.48;
      rod([x,0,z],[x,7.24,z],.112,steel);
      rod([x,6.615,z],[x-s*1.45,7.27,z],.093,steel);
      b(x-s*1.479,7.229,z,.84,.148,.36,black);
      b(x-s*1.479,7.151,z,.79,.039,.35,0xffda94,0,0,0,4,1,1.55);
      if(z<10) cable([x,7,z],[x,7,z+13],1.06);
    }
  }
  for(const z of [-15,-2,18]) {
    for(const drop of [1,1.44])cable([-8,7.4,z],[8,7.22,z-2],drop);
  }
  for(const z of [-21.6,21.6]){
    block(0,z,17,.85,6);
    b(0,2.73,z,17,5.46,.841,steel);
    for(let i=-5;i<=5;i++) b(i*1.49,2.73,z,.158,5.56,1.1,black);
  }
  // Main quarantine gate and the overhead bridge.
  for(const z of [-20.9,-7.8]){
    for(const s of [-1,1]){
      const x=s*6.93;
      b(x,3.472,z,.46,6.945,.703,steel);
      b(x,2.25,z,.56,4.5,.799,ochre);
      block(x,z,.56,.8,6.9);
      rod([x,3.64,z],[x-s*2.24,5.37,z],.198,steel);
      lamp(x,6.79,z,0xff270b,1.4);
    }
    b(0,5.393,z,15,.419,1.753,steel);
    for(let j=-9;j<=9;j++) b(j*.8,6.11,z,.042,1.233,.049,black);
    for(const h of [5.8,6.51]) b(0,h,z,15,.068,.073,steel);
    if(z>-10){
      b(0,5.807,z+.613,7.505,1.392,.256,black);
      b(0,6.515,z+.66,7.6,.065,.282,ochre);
      signs.push([0,5.83,z+.751,7.373,1.26,'CUARENTENA   //   07']);
      for(const s of [-1,1]) lamp(s*3.52,5.12,z+.83,0xff5a0d,1.35);
    }
  }
  b(0,2,-20.94,5,4,.849,black);
  for(const s of [-1,1]) {
    b(s*2.375,2,-20.479,.096,4,.135,0x5bffcc,0,0,0,4,1,1);
    lamp(s*2.375,3.83,-20.4,0x39ffd1,1.51);
  }
  signs.push([0,3,-20.487,4,.861,'EXTRACCIÓN']);
  container(-6.61,0,2.3,rust);container(-6.61,2.62,2.23,0x395459);
  container(6.58,0,-9,0x3b5556);container(6.58,2.62,-9,rust);
  container(-6.58,0,-13,0x695444);container(6.58,0,17.63,rust);
  van(5.44,4.429,0xb9b29d); van(-4.74,-5.21,0x586060);
  barricade(-3.53,5.71);barricade(3.26,-6.18);barricade(-2.77,-12.8);
  barricade(2.15,16.13);
  for(const [x,z] of [[-2,6.6],[-4.9,7],[3.63,6.5],[4.1,6.9],[-2.72,-3],[2.27,-5],[-4.9,-10]]){
    b(x,.053,z,.46,.085,.46,black);
    b(x,.341,z,.39,.561,.39,0xff5917,0,0,0,8,.187);
    b(x,.394,z,.223,.123,.223,ivory,0,0,0,8,.72);
  }
  // Port skyline, stacks, gantries and suspended hooks.
  for(let i=0;i<74;i++){
    const a=i*2.4,d=32+rnd()*52,h=4+rnd()*25;
    b(d*cos(a),h*.5,d*sin(a),3+rnd()*6,h,4+rnd()*7,steel);
  }
  for(const x of [-11,-7.5,19,23]){
    const h=x===-11?25:19;
    b(x,h/2,-38,2.68,h,2.68,concrete,0,0,0,12,.59);
    for(let j=0;j<3;j++) b(x,h-j*2.15-.88,-38,1.71+j*.104,1.06,1.71+j*.104,rust,0,0,0,12);
    lamp(x,h,-38,0xff2910,1.2);
  }
  for(const [x,z,h] of [[-14,-25,13.5],[14,-31,17.4],[10,29,17]]){
    const d=Math.sign(x);
    for(const s of [-1,1]){
      b(x+s*.71,h*.5,z,.23,h,.28,rust);
      for(let i=0;i<9;i++)rod([x+s*.7,h*i/9,z],[x-s*.7,h*(i+1)/9,z],.134,rust);
    }
    b(x-d*3.91,h,z,17,.48,1.443,rust);
    b(x,h+1.74,z,.171,4.1,.231,steel);
    b(x+d*3,h-.62,z,2.393,1.52,1.7,black);
    rod([x,h+3.81,z],[x-d*12.317,h,z],.073,black);
    rod([x,h+3.81,z],[x+d*4.21,h,z],.073,black);
    for(const s of [-1,1]) rod([x-d*9+s*.36,h,z],[x-d*9,h-4,z],.049,black);
    b(x-d*9,h-4,z,.476,.682,.36,ochre);
  }
  for(let j=0;j<492;j++){
    const s=rnd()<.5?-1:1,x=s*(1+6.8*Math.sqrt(rnd())),z=rnd()*40-20;
    if(j%4===0) b(x,.019,z,.12+rnd()*.193,.012,.18,ivory,0,rnd()*PI);
    else b(x,.032,z,.143,.112*rnd()+.01,.101,0x373635,.012,rnd()*PI,0,5,.59);
    if(Math.abs(x)>6) for(let k=0;k<4;k++)
      m.face([x-.041,0,z],[x+.041,0,z],[x+rnd()-.5,rnd()*.683,z+rnd()-.5],null,0x868048);
  }
  return {mesh:new Float32Array(m.vertices),obstacles,lights,signs};
}
if(typeof module!=='undefined') module.exports=makePort;
