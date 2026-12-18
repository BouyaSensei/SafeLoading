//! Page servie par le demon. Tout est dans la constante : aucun fichier externe.

pub const PAGE: &str = r#"<!doctype html>
<html lang="fr"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>SafeLoad — GPU Strata / ComfyUI</title>
<style>
:root{--bg:#0e1116;--card:#161b22;--line:#262d38;--tx:#e6edf3;--dim:#8b949e;
--green:#3fb950;--red:#f85149;--yellow:#d29922;--blue:#58a6ff}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--tx);
font:14px/1.5 ui-sans-serif,system-ui,"Segoe UI",sans-serif;padding:20px}
h1{font-size:17px;margin:0;display:flex;align-items:center;gap:10px}
h1 span{font-weight:400;color:var(--dim);font-size:13px}
.wrap{max-width:1000px;margin:0 auto;display:flex;flex-direction:column;gap:14px}
.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:14px 16px}
.row{display:flex;gap:14px;flex-wrap:wrap}
.row>.card{flex:1;min-width:220px}
.lamp{display:flex;align-items:center;gap:9px;padding:8px 0}
.dot{width:15px;height:15px;border-radius:50%;flex:none;background:#333;
box-shadow:0 0 0 3px rgba(255,255,255,.04)}
.dot.green{background:var(--green);box-shadow:0 0 12px var(--green)}
.dot.red{background:var(--red);box-shadow:0 0 12px var(--red)}
.dot.yellow{background:var(--yellow);box-shadow:0 0 12px var(--yellow);animation:pulse 1.1s infinite}
@keyframes pulse{50%{opacity:.35}}
.lamp b{font-weight:600}
.lamp small{color:var(--dim)}
.badge{display:inline-block;padding:2px 9px;border-radius:20px;font-size:12px;
border:1px solid var(--line);background:#0d1117}
.badge.c0{border-color:var(--green);color:var(--green)}
.badge.c1{border-color:var(--blue);color:var(--blue)}
.badge.c2{border-color:var(--yellow);color:var(--yellow)}
.badge.c9{border-color:var(--red);color:var(--red)}
.steps{list-style:none;margin:10px 0 0;padding:0}
.steps li{display:flex;gap:10px;padding:7px 0;border-top:1px solid var(--line);align-items:flex-start}
.steps li:first-child{border-top:0}
.mark{width:18px;height:18px;border-radius:50%;flex:none;margin-top:1px;
border:2px solid var(--dim);display:grid;place-items:center;font-size:11px}
.mark.done{border-color:var(--green);background:var(--green);color:#04140a}
.mark.failed{border-color:var(--red);background:var(--red);color:#fff}
.mark.running{border-color:var(--yellow);border-top-color:transparent;animation:spin .8s linear infinite}
.mark.skipped{border-color:var(--dim);opacity:.5}
.mark.pending{opacity:.35}
@keyframes spin{to{transform:rotate(360deg)}}
.steps .t{flex:1}
.steps .t b{font-weight:600}
.steps .t small{display:block;color:var(--dim);font-size:12px}
.steps .d{color:var(--dim);font-size:12px;font-variant-numeric:tabular-nums}
.bar{height:5px;background:#0d1117;border-radius:4px;overflow:hidden;margin-top:8px}
.bar i{display:block;height:100%;background:var(--blue);transition:width .4s}
.err{color:var(--red);margin-top:8px;font-size:13px}
.metrics{display:flex;gap:18px;flex-wrap:wrap;font-variant-numeric:tabular-nums}
.metrics div{min-width:110px}
.metrics small{display:block;color:var(--dim);font-size:12px}
.metrics b{font-size:17px;font-weight:600}
button{background:#21262d;color:var(--tx);border:1px solid var(--line);
border-radius:7px;padding:8px 14px;font:inherit;cursor:pointer}
button:hover:not(:disabled){border-color:var(--dim)}
button:disabled{opacity:.4;cursor:not-allowed}
button.primary{background:#1f6feb;border-color:#1f6feb}
button.danger:hover:not(:disabled){border-color:var(--red);color:var(--red)}
.log{max-height:200px;overflow:auto;font:12px/1.6 ui-monospace,Consolas,monospace}
.log div{padding:2px 0;border-top:1px solid var(--line);display:flex;gap:8px}
.log div:first-child{border-top:0}
.log time{color:var(--dim);flex:none}
.hist li{display:flex;gap:10px;padding:5px 0;border-top:1px solid var(--line);font-size:13px}
.hist{list-style:none;margin:0;padding:0}
.ok{color:var(--green)}.ko{color:var(--red)}
.off{opacity:.55}
h2{font-size:13px;text-transform:uppercase;letter-spacing:.06em;color:var(--dim);margin:0}
</style></head><body><div class="wrap">

<div class="card"><h1>SafeLoad <span>partage de GPU entre Strata et ComfyUI</span>
<span id="clock" style="margin-left:auto"></span></h1></div>

<div class="row">
<div class="card">
<h2>Qui tient la GPU</h2>
<div class="lamp"><i class="dot" id="ds"></i><b>Strata</b><small id="ms"></small></div>
<div class="lamp"><i class="dot" id="dc"></i><b>ComfyUI</b><small id="mc"></small></div>
<div style="margin-top:8px"><span class="badge" id="badge">—</span></div>
<div class="err" id="err" hidden></div>
<div style="margin-top:12px;display:flex;gap:8px">
<button class="primary" id="bA">Acquire — images</button>
<button id="bR">Release — texte</button>
<button class="danger" id="bK" title="Tue ComfyUI de force puis rend la GPU à Strata">⚠ Coupe ComfyUI</button>
<button class="danger" id="bS">Arrêter</button>
</div></div>

<div class="card"><h2>Mesures</h2><div class="metrics" id="m"></div>
<div class="bar"><i id="barS" style="width:0"></i></div>
<canvas id="chart" width="940" height="120" style="width:100%;height:120px;margin-top:10px"></canvas>
<div style="display:flex;gap:14px;font-size:12px;color:var(--dim);margin-top:4px">
<span><i style="display:inline-block;width:10px;height:3px;background:var(--blue);vertical-align:middle"></i> VRAM utilisée</span>
<span><i style="display:inline-block;width:10px;height:3px;background:var(--green);vertical-align:middle"></i> Charge GPU</span>
<span id="chartnote" style="margin-left:auto"></span></div>
<small style="color:var(--dim)" id="who">—</small></div>
</div>

<div class="card"><h2>Séquence en cours</h2><ul class="steps" id="steps"></ul>
<div class="bar"><i id="bar" style="width:0"></i></div></div>

<div class="card"><h2>Dernières séquences</h2><ul class="hist" id="hist"></ul></div>

<div class="card"><h2>Journal</h2><div class="log" id="log"></div></div>
</div>

<script>
const $=id=>document.getElementById(id);
const hhmm=s=>new Date(s*1000).toLocaleTimeString('fr-FR');
const esc=s=>String(s??'').replace(/[&<>]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;'}[c]));

async function post(p){
  const r=await fetch(p,{method:'POST'});
  return r.json();
}
$('bA').onclick=async e=>{e.target.disabled=true;await post('/api/acquire');refresh();};
$('bR').onclick=async e=>{e.target.disabled=true;await post('/api/release');refresh();};
$('bS').onclick=async e=>{if(!confirm('Arrêter SafeLoad ? (la GPU sera rendue à Strata)'))return;e.target.disabled=true;await post('/api/release');await post('/api/stop');};
$('bK').onclick=async e=>{if(!confirm('Couper ComfyUI de force ? La GPU sera rendue à Strata juste après.'))return;e.target.disabled=true;const r=await post('/api/panic');await refresh();e.target.disabled=false;e.target.textContent=r.ok?'⚠ Coupe ComfyUI':'⚠ Échec — réessayer';};

function stepHtml(s){
  const mark={pending:'○',running:'',done:'✓',failed:'✕',skipped:'—'}[s.state]||'';
  const dur=s.started&&s.ended?` · ${s.ended-s.started}s`:'';
  return `<li><i class="mark ${s.state||'pending'}">${mark}</i><div class="t">
    <b>${esc(s.label)}</b>${s.detail?`<small>${esc(s.detail)}</small>`:''}</div>
    <span class="d">${dur}</span></li>`;
}

// Historique des mesures pour la courbe (cote client, 120 echantillons).
const hist={vram:[],util:[]};
const HIST_MAX=120;
function drawChart(){
  const c=$('chart'),x=c.getContext('2d');
  const w=c.width,h=c.height;
  x.clearRect(0,0,w,h);
  // grille
  x.strokeStyle='#262d38';x.lineWidth=1;x.beginPath();
  for(let i=1;i<4;i++){const y=h*i/4;x.moveTo(0,y);x.lineTo(w,y);}x.stroke();
  const line=(arr,color)=>{
    if(arr.length<2)return;
    x.strokeStyle=color;x.lineWidth=2;x.beginPath();
    arr.forEach((v,i)=>{
      const px=i/(HIST_MAX-1)*w, py=h-1-Math.max(0,Math.min(100,v))/100*(h-6);
      i?x.lineTo(px,py):x.moveTo(px,py);});
    x.stroke();
  };
  line(hist.vram,'#58a6ff');
  line(hist.util,'#3fb950');
}

async function refresh(){
  let d;
  try{ d=await (await fetch('/api/state')).json(); }catch(e){ return; }
  $('ds').className='dot '+d.lights.strata;
  $('dc').className='dot '+d.lights.comfyui;
  $('ms').textContent=d.strata.reachable?((d.strata.state.instances||[])
      .map(i=>i.model).join(', ')||'aucun modèle chargé'):'invisible';
  $('mc').textContent=d.comfyui.alive?(d.comfyui.device||'répond')+' · pid '+(d.comfyui.pid||'—'):'arrêté';
  $('badge').className='badge c'+d.code;
  $('badge').textContent='Code '+d.code+' · '+d.phase_label;
  $('err').hidden=!d.last_error; $('err').textContent=d.last_error||'';
  const g=d.gpu;
  $('m').innerHTML=g?`
    <div><small>VRAM</small><b>${(g.used_mib/1024).toFixed(1)}</b> / ${(g.total_mib/1024).toFixed(0)} Go</div>
    <div><small>Libre</small><b>${(g.free_mib/1024).toFixed(1)}</b> Go</div>
    <div><small>GPU</small><b>${g.util_pct}</b> %</div>
    <div><small>Temp</small><b>${g.temp_c}</b> °C</div>
    <div><small>Puissance</small><b>${g.power_w}</b> W</div>
    <div><small>RAM libre</small><b>${(d.ram.free_mib/1024).toFixed(1)}</b> Go</div>`:'';
  if(g){
    hist.vram.push(g.used_mib/g.total_mib*100);
    hist.util.push(g.util_pct);
    while(hist.vram.length>HIST_MAX){hist.vram.shift();hist.util.shift();}
    $('chartnote').textContent=hist.vram.length<2?'collecte…':'100 % = total · '+hist.vram.length+' relevés';
  }
  drawChart();
  $('barS').style.width=g?(g.used_mib/g.total_mib*100)+'%':'0';
  $('who').textContent=d.busy?'une opération est en cours':'inactif';

  const run=d.run;
  $('steps').innerHTML=run?run.steps.map(stepHtml).join(''):
    '<li><div class="t"><b>Aucune séquence en cours</b><small>Les étapes apparaîtront ici dès qu\'tu demandes Acquire ou Release.</small></div></li>';
  if(run){const [done,total]=progress(run);$('bar').style.width=(total?done/total*100:0)+'%';}
  else $('bar').style.width='0';

  $('hist').innerHTML=(d.history||[]).map(r=>{
    const [done,total]=progress(r);
    return `<li><span class="${r.ok?'ok':'ko'}">${r.ok?'✓':'✕'}</span>
      <span>${r.kind==='acquire'?'Acquire':'Release'}</span>
      <span style="color:var(--dim)">${hhmm(r.started)} · ${done}/${total} étapes · ${(r.finished-r.started)}s</span>
      ${r.error?`<span class="ko" style="flex:1;overflow:hidden;text-overflow:ellipsis">${esc(r.error)}</span>`:''}
      </li>`;}).join('')||'<li style="color:var(--dim)">aucune pour l\'instant</li>';

  $('log').innerHTML=(d.events||[]).map(e=>
    `<div><time>${hhmm(e.ts)}</time><span>${esc(e.msg)}</span></div>`).join('');

  $('clock').textContent=new Date().toLocaleTimeString('fr-FR');
  const busy=!!d.busy;
  $('bA').disabled=busy;$('bR').disabled=busy;
}
function progress(run){
  const total=run.steps.length;
  const done=run.steps.filter(s=>['done','failed','skipped'].includes(s.state)).length;
  return [done,total];
}
refresh();setInterval(refresh,1500);
</script></body></html>"#;
