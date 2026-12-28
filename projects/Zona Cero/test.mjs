// Run with node --test "projects/Zona Cero/test.mjs".
import {test} from 'node:test';
import assert from 'node:assert/strict';
import Z from './Web/model.js';
import makePort from './Web/port.js';
import createGame from './Web/game.js';

const port=makePort(Z);
const play=()=>{
  const g=createGame(Z,port);
  g.s.mode='play';
  return g;
};
function tick(g,seconds){
  for(let i=0;i<Math.round(90*seconds);i++) g.update(1/90);
}
test('pause, fire, reload, medkit and reset',()=>{
  const g=play(),s=g.s;
  s.mode='pause';g.keys.add('KeyW');tick(g,2);
  assert.deepEqual(s.pos,Z.spawn);
  g.keys.clear();s.mode='play';s.fire=true;tick(g,.39);
  assert.equal(s.kills,1);s.fire=false;g.action('KeyR');tick(g,1.6);
  assert.equal(s.ammo,30);
  s.hp=25;g.action('KeyF');assert.equal(s.hp,80);assert.equal(s.kits,1);
  g.reset();assert.equal(s.kills,0);assert.equal(s.kits,2);
});
test('jump clears a barrier that blocks walking',()=>{
  const g=play();
  g.s.pos=[-3.4,0,7.31];g.keys.add('KeyW');
  tick(g,.5);assert.ok(g.s.pos[2]>6.3);
  g.action('Space');tick(g,1);
  assert.ok(g.s.pos[2]<5&&g.s.ground);
});
test('the horde catches an idle player',()=>{
  const g=play();tick(g,40);
  assert.equal(g.s.mode,'dead');
});
test('a charged pulse slows the horde and expires',()=>{
  const g=play(),e=g.s.enemies[0];
  g.s.charge=4;g.action('KeyQ');tick(g,1);
  assert.equal(g.s.charge,0);assert.ok(e.pos[2]>3&&e.pos[2]<3.3);
  tick(g,3.2);assert.equal(g.s.pulse,0);
});
test('all waves and extraction by aiming and moving',()=>{
  const g=play(),s=g.s;
  for(let i=0;i<90*90&&!s.exit;i++){
    const enemy=s.enemies.slice().sort((a,b)=>Math.hypot(...Z.sub(a.pos,s.pos))-Math.hypot(...Z.sub(b.pos,s.pos)))[0];
    s.fire=!!enemy;
    if(enemy){
      const [x,,z]=Z.sub(enemy.pos,s.pos),d=Math.hypot(x,z);
      s.yaw=Math.atan2(x,-z)-Math.asin(Math.min(1,.67/d));
      s.pitch=Math.atan2(1.716-1.21*enemy.size,Math.max(.2,d));
    }
    g.update(1/90);
  }
  assert.equal(s.kills,20);
  s.fire=false;s.yaw=0;g.keys.add('KeyW');tick(g,9);
  assert.equal(s.mode,'won');
});
