// Geometry is shared by the WebGL renderer and the offline ASH1 writer.
// Vertex layout: xyz, normal, RGB, bone, emissive. Y up, forward -Z.
const ZC = (() => {
  const {sin,cos,hypot,PI} = Math, tau=2*PI;
  const add=(a,b)=>a.map((v,i)=>v+b[i]), sub=(a,b)=>a.map((v,i)=>v-b[i]);
  const mul=(a,k)=>a.map(v=>v*k), unit=a=>mul(a,1/(hypot(...a)||1));
  const cross=([a,b,c],[x,y,z])=>[b*z-c*y,c*x-a*z,a*y-b*x];
  const rgb=c=>[c>>16,(c>>8)&255,c&255].map(v=>v/255);
  function rotate([x,y,z],a=0,b=0,c=0){
    [y,z]=[cos(a)*y-sin(a)*z,sin(a)*y+cos(a)*z];
    [x,z]=[cos(b)*x+sin(b)*z,cos(b)*z-sin(b)*x];
    return [x*cos(c)-y*sin(c),x*sin(c)+y*cos(c),z];
  }
  function builder(){
    const vertices=[];
    let bone=0;
    function face(a,b,c,d,color,glow=0){
      const normal=unit(cross(sub(b,a),sub(c,a))), col=rgb(color);
      for(const p of d?[a,b,c,a,c,d]:[a,b,c])
        vertices.push(...p,...normal,...col,bone,glow);
    }
    // A tapered prism with optional bevels and an arbitrary local orientation.
    function part(x,y,z,w,h,d,color,rx=0,ry=0,rz=0,n=4,top=1,glow=0){
      const transform=p=>add([x,y,z],rotate(p,rx,ry,rz));
      const ring=(height,f)=>Array.from({length:n},(_,i)=>{
        const angle=tau*(i+.5)/n, r=.5*f/(n===4?Math.SQRT1_2:1);
        return transform([w*r*cos(angle),height,d*r*sin(angle)]);
      });
      const low=ring(-h/2,1), high=ring(h/2,top);
      for(let i=0;i<n;i++){
        const j=(i+1)%n;
        face(low[i],high[i],high[j],low[j],color,glow);
        if(i>0&&i<n-1){
          face(low[0],low[i],low[j],null,color,glow);
          face(high[0],high[j],high[i],null,color,glow);
        }
      }
    }
    function rod(a,b,r,c,n=5,glow=0){
      const [x,y,z]=sub(b,a),len=hypot(x,y,z);
      part(...mul(add(a,b),.5),r,len,r,c,Math.acos(y/len),Math.atan2(x,z),0,n,1,glow);
    }
    return {vertices,part,face,rod,joint(i){bone=i}};
  }
  const steel=0x283134, black=0x14191c, ochre=0xf18a26, red=0xc53019;
  function actor(infected=false){
    const m=builder(), b=m.part, rod=m.rod;
    const skin=infected?0xa5a18a:0x835b46, cloth=infected?0x787955:0x435053;
    const vest=infected?0x5d3126:0x293335;
    for(const side of [-1,1]){
      const x=side*.117;
      m.joint(side<0?1:3);
      b(x,.706,0,.217,.43,.233,cloth,0,0,-side*.032,8,1.11);
      b(x*1.61,.69,.018,.106,.2,.21,vest,0,0,0,6);
      b(x,.55,0,.232,.046,.239,black);
      m.joint(side<0?2:4);
      b(x,.352,0,.16,.376,.184,cloth,0,0,0,8,1.19);
      b(x,.46,-.079,.158,.165,.106,steel,0,0,0,6);
      b(x,.18,0,.187,.202,.207,black,0,0,0,8);
      b(x,.078,-.046,.187,.137,.317,steel,0,0,0,8,.94);
      b(x,.03,-.05,.193,.056,.33,black,0,0,0,8);
    }
    m.joint(0);
    b(0,1.156,0,.4,.58,.302,cloth,0,0,0,8,1.36);
    b(0,1.27,0,.484,.378,.361,vest,0,0,0,8,1.11);
    b(0,.964,0,.482,.092,.369,black,0,0,0,8);
    b(0,1.502,-.04,.169,.19,.176,skin,0,0,0,8);
    const hz=infected?-.165:-.057;
    b(0,1.649,hz,.252,.285,.269,skin,.08,0,0,8,1.04);
    b(0,1.57,hz-.081,.186,.149,.154,infected?0x572a27:black,0,0,0,6);
    if(infected){
      for(const s of [-1,1]){
        b(s*.056,1.682,hz-.128,.098,.072,.035,0x391f1b,0,0,s*.19);
        b(s*.055,1.68,hz-.15,.055,.025,.019,0xff3411,0,0,s*.2,4,1,3);
        b(.153*s,1.279,-.19,.065,.37,.023,0xcf6618,0,0,-s*.11);
      }
      for(let i=0;i<6;i++) b((i-2.5)*.026,1.598,hz-.165,.02,.03,.02,0xdac6a6);
      for(let i=0;i<9;i++) b(.18*sin(i*2),1.06+i*.048,-.185,.1,.052,.034,0x68261c,0,0,i);
      for(let i=0;i<5;i++) b(.19-i*.082,1.53,.082,.083,.26+.13*sin(i),.105,0x88321c,-.6,0,i*.32-.5,5,.09);
    } else {
      // Helmet, radio, plate carrier and rescue markings.
      b(0,1.72,hz,.325,.193,.356,0x485050,.06,0,0,10,.85);
      b(0,1.826,hz,.276,.055,.305,steel,.06,0,0,10,.6);
      b(0,1.676,hz,.34,.05,.378,black,.06,0,0,10);
      b(0,1.661,hz-.151,.266,.089,.093,0x191f22);
      b(0,1.48,0,.399,.117,.387,0x803c24,.13,0,0,9,.85);
      b(0,1.251,.224,.406,.49,.208,0x212727,.08,0,0,8,.95);
      b(0,1.25,.313,.326,.332,.081,0x3f4540,.08,0,0,8);
      for(let j=0;j<4;j++) b(0,1.11+j*.055,.365,.304,.027,.023,black);
      b(0,1.374,.361,.189,.071,.023,black);
      for(let j=-1;j<=1;j++) b(j*.047,1.376,.377,.028,.051,.01,ochre,0,0,-.32,4,1,.32);
      rod([-.191,1.383,.21],[-.228,1.832,.24],.012,black);
      for(const s of [-1,1]){
        b(s*.15,1.63,hz,.064,.155,.135,black,0,0,0,8);
        b(s*.111,1.716,hz+.118,.049,.042,.052,ochre);
        b(s*.206,1.201,.216,.094,.229,.115,steel);
        b(s*.215,1.24,.217,.095,.025,.119,black);
        b(s*.182,.966,.131,.114,.158,.133,0x464737);
        b(s*.177,1.405,.1,.086,.162,.296,black,-.38);
      }
      // Carbine, stock, rail, barrel shroud, front sight, magazine and optic.
      b(.196,1.416,-.293,.09,.111,.37,black);
      b(.196,1.423,-.609,.106,.141,.408,steel);
      b(.196,1.43,-.924,.099,.129,.331,black);
      b(.196,1.3,-.685,.076,.235,.131,steel,.19);
      rod([.196,1.431,-1],[.196,1.431,-1.275],.046,steel,8);
      rod([.196,1.431,-1.21],[.196,1.431,-1.34],.071,black,8);
      rod([.196,1.54,-.506],[.196,1.54,-.667],.124,black,8);
      b(.196,1.51,-1,.02,.085,.04,steel);
      for(let i=0;i<7;i++) b(.196,1.433,-.80-i*.041,.11,.135,.018,steel);
    }
    for(const s of [-1,1]){
      m.joint(s<0?5:6);
      const shoulder=[s*.266,1.39,0];
      const elbow=infected?[s*.36,1.17,-.26]:s>0?[.399,1.155,-.249]:[-.21,1.16,-.445];
      const hand=infected?[s*.255,1.22,-.63]:s>0?[.196,1.34,-.489]:[.161,1.37,-.85];
      rod(shoulder,elbow,.19,cloth,8);
      rod(shoulder,add(shoulder,mul(sub(elbow,shoulder),.64)),.217,vest,8);
      if(!infected) rod(add(shoulder,mul(sub(elbow,shoulder),.46)),add(shoulder,mul(sub(elbow,shoulder),.57)),.225,ochre,8);
      rod(elbow,hand,.129,infected?skin:steel,7);
      b(...hand,.134,.134,.166,infected?skin:black,0,0,0,7);
      if(infected) for(let j=0;j<4;j++) b(hand[0]+(j-1.5)*.03,hand[1]-.013,hand[2]-.093,.022,.032,.114,0x653f36,.25);
    }
    return new Float32Array(m.vertices);
  }
  function pose(phase,amount,infected=false,recoil=0){
    const stride=sin(phase)*amount, bob=.018*cos(phase*2)*amount+.005*sin(phase);
    const mats=[];
    function axis(p,a,shift=[0,0,0]){
      const t=add(sub(p,rotate(p,a)),shift);
      mats.push(1,0,0,0, 0,cos(a),sin(a),0, 0,-sin(a),cos(a),0, ...t,1);
    }
    axis([0,1,0],infected?-.25+.04*sin(phase):recoil,[0,bob,0]);
    for(const s of [-1,1]){
      const angle=s*stride*.598;
      axis([0,.914,0],angle);
      const knee=[0,.49,0], delta=sub(rotate([0,-.424,0],angle),[0,-.424,0]);
      axis(knee,angle-.67*Math.max(0,s*cos(phase))*amount,delta);
    }
    for(const s of [-1,1]) axis([0,1.38,0],infected?.19+s*.41*stride:recoil,[0,bob,infected?-.11:0]);
    return new Float32Array(mats);
  }
  const waves=[
    [[.66,3],[-3,-1],[3.6,-3],[-1.4,-10],[5,-13]],
    [[-5,1],[4.6,1],[.8,-5],[-2,-9],[3,-12],[-4.5,-15],[.1,-18]],
    [[0,-12,1.5],[-3,-3],[5,-5],[-1.2,-9],[1.2,-14],[-3.9,-16],[4.4,-17],[0,-19]]
  ];
  return {actor,pose,builder,rotate,add,sub,mul,unit,cross,steel,black,ochre,red,waves,spawn:[0,0,12],exit:[0,0,-19]};
})();
if(typeof module!=='undefined') module.exports=ZC;
