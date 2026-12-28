// A single HTML for copying to another computer. No build step for index.html.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
const read=path=>readFileSync(new URL(path,import.meta.url),'utf8');
const html=read('index.html')
  .replace('<link rel="stylesheet" href="Web/game.css">',()=>'<style>'+read('Web/game.css')+'</style>')
  .replace(/<script src="(Web\/\w+\.js)"><\/script>/g,(_,file)=>'<script>'+read(file)+'</script>');
const dest=new URL('../../target/Zona Cero.html',import.meta.url);
mkdirSync(new URL('.',dest),{recursive:true});
writeFileSync(dest,html);
console.log(dest.href);
