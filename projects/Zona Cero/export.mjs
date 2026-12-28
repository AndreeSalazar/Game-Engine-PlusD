// node "projects/Zona Cero/export.mjs" [--check]
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import Z from './Web/model.js';
import makePort from './Web/port.js';
const port=makePort(Z), actor=Z.actor(), check=process.argv.includes('--check');
function output(file,value){
  const path=new URL(file,import.meta.url);
  if(check){
    assert(readFileSync(path).equals(Buffer.from(value)),file+' difiere de su fuente');
  }else{
    mkdirSync(new URL('.',path),{recursive:true});
    writeFileSync(path,value);
  }
  console.log(check?'OK':'Escrito',file,value.length);
}
const json=(file,value)=>output(file,JSON.stringify(value,null,2)+'\n');
function mesh(name,data,pose){
  assert(data.length%33===0&&data.every(Number.isFinite));
  const vertices=[],indices=[],ids=[],unique=new Map();
  for(let i=0;i<data.length;i+=11){
    const v=Array.from(data.subarray(i,i+9)),joint=data[i+9];
    assert(Number.isInteger(joint)&&joint>=0&&joint<7);
    if(pose){
      for(const offset of [0,3]){
        const start=joint*16;
        const [x,y,z]=v.slice(offset,offset+3);
        for(let j=0;j<3;j++){
          const k=start+j;
          v[offset+j]=pose[k]*x+pose[k+4]*y+pose[k+8]*z+(offset===0?pose[k+12]:0);
        }
      }
    }
    // Convert authored sRGB swatches to the linear tint consumed by ash.
    for(let j=6;j<9;j++)v[j]=Math.pow(v[j],2.2);
    const key=[...v,joint].join(',');
    if(!unique.has(key)){
      unique.set(key,ids.length);ids.push(joint);vertices.push(...v);
    }
    indices.push(unique.get(key));
  }
  assert(ids.length<=1_000_000&&indices.length<=3_000_000);
  const bytes=Buffer.alloc(12+vertices.length*4+indices.length*4);
  bytes.write('ASH1');bytes.writeUInt32LE(ids.length,4);bytes.writeUInt32LE(indices.length,8);
  vertices.forEach((v,i)=>bytes.writeFloatLE(v,12+i*4));
  indices.forEach((v,i)=>bytes.writeUInt32LE(v,12+vertices.length*4+i*4));
  output('Assets/'+name+'.ashmesh',bytes);
  return ids;
}
function motion(ids){
  const frames=25,joints=7;
  const clip=Buffer.alloc(4*(9+5*ids.length+2+2*frames*joints*12));
  let offset=0;
  const u=n=>{clip.writeUInt32LE(n,offset);offset+=4};
  const f=n=>{clip.writeFloatLE(n,offset);offset+=4};
  u(0);u(ids.length);u(joints);u(frames);f(.92);f(0);f(0);f(0);u(0);
  for(const id of ids){u(id);u(0);u(65535);u(0);u(3)}
  for(const walking of [1,0]){
    if(!walking){u(frames);f(3.8)}
    for(let i=0;i<frames;i++){
      const bones=Z.pose(2*Math.PI*i/(frames-1),walking);
      for(let j=0;j<joints;j++)for(let row=0;row<3;row++)for(let col=0;col<4;col++)
        f(bones[16*j+4*col+row]);
    }
  }
  assert.equal(offset,clip.length);
  output('Assets/Guardia.locomocion',clip);
}
motion(mesh('Guardia',actor));
mesh('Muelle',port.mesh);
mesh('Infectado',Z.actor(true),Z.pose(.75,.66,true));
const start_scene='Assets/Muelle.scene.json';
for(const [x,z] of Z.waves.flat()){
  assert(!port.obstacles.some(([a,b,c,d])=>x>a-.26&&x<c+.26&&z>b-.26&&z<d+.26),
    'Infectado dentro de cobertura');
}
json('ProjectSettings/Project.json',{format_version:1,name:'Zona Cero',start_scene,window_size:[1280,720]});
// Native light budget is eight. Keep the exit, both vans and nearby barriers.
json('Assets/Muelle.scene.lights.json',port.lights.filter(([,y])=>y<4).slice(0,8).map(([x,y,z,c])=>({
  position:[x,y+.19,z+.32],radius:5.5,color:c===0x39ffd1?[.08,1,.64]:[1,.096,.022],lumens:1780
})));
json(start_scene,{
  daylight:{weather:'sunny',hour:19,dir:[.27,.214,-.939],dir_col:[1,.53,.21],sky_col:[1,.83,.72],
    dir_strength:2.4,ambient:1.02,cloud_cover:.24,exposure_ev:.27},
  origin:[0,0],shape:[9,9],step:[6,6],heights:Array(81).fill(-.01),water:[-24,-24,24,24,-9],
  prop_file:'Guardia.ashmesh',motion_file:'Guardia.locomocion',actor_position:Z.spawn,
  world_walk:true,camera_target:[0,1.5,12],
  layers:[{file:'Muelle.ashmesh',material:9,bounds:[-24,-24,24,24]}],
  obstacles:port.obstacles.map(box=>box.slice(0,4).map(n=>+n.toFixed(4))),
  outbreak:{title:'Zona Cero',mesh:'Infectado.ashmesh',waves:Z.waves.map(w=>w.map(([x,z,s=1])=>[x,z,s])),exit:[Z.exit[0],Z.exit[2]]}
});
