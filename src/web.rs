//! Page servie par le demon. Tout est dans la constante : aucun fichier externe.
//!
//! Design : une seule teinte (vert-de-printemps 158) pour tout l'habillage,
//! ambre pour « en cours », rouge pour l'echec. Fonte d'affichage Cascadia Code
//! (present sur Windows) pour la marque, les chiffres et les eyebrows ; corps en
//! police systeme. Theme sombre par defaut, clair persiste.

pub const PAGE: &str = r#"<!doctype html>
<html lang="fr" data-theme="dark"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>SafeLoading — GPU Strata / Basalt / ComfyUI</title>
<link rel="icon" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Crect width='16' height='16' rx='4' fill='%2326a97a'/%3E%3C/svg%3E">
<style>
:root{
  --s1:4px;--s2:8px;--s3:12px;--s4:16px;--s5:24px;--s6:40px;
  --ease:cubic-bezier(.2,.7,.2,1);
  --font-disp:"Cascadia Code",ui-monospace,Consolas,monospace;
  --font-body:system-ui,"Segoe UI",sans-serif;
  --font-mono:ui-monospace,"Cascadia Mono",Consolas,monospace;
}
:root,[data-theme="dark"]{
  color-scheme:dark;
  --bg:hsl(158 24% 8%); --panel:hsl(158 22% 12%); --raised:hsl(158 20% 16%);
  --line:hsl(158 14% 22%); --tx:hsl(158 12% 94%); --dim:hsl(158 10% 74%);
  --faint:hsl(158 8% 57%);
  --acc:hsl(158 55% 45%); --acc-ink:hsl(158 24% 9%); --acc-soft:hsl(158 55% 45% / .16);
  --warn:hsl(38 80% 58%); --warn-soft:hsl(38 80% 58% / .16);
  --bad:hsl(4 75% 62%); --bad-soft:hsl(4 75% 62% / .16);
}
[data-theme="light"]{
  color-scheme:light;
  --bg:hsl(158 24% 98%); --panel:hsl(158 22% 94%); --raised:hsl(158 20% 91%);
  --line:hsl(158 14% 82%); --tx:hsl(158 12% 12%); --dim:hsl(158 10% 36%);
  --faint:hsl(158 8% 39%);
  --acc:hsl(158 55% 30%); --acc-ink:hsl(158 24% 98%); --acc-soft:hsl(158 55% 30% / .12);
  --warn:hsl(32 85% 34%); --warn-soft:hsl(32 85% 34% / .12);
  --bad:hsl(4 70% 40%); --bad-soft:hsl(4 70% 40% / .12);
}
*{box-sizing:border-box}
html{background:var(--bg)}
body{margin:0;background:var(--bg);color:var(--tx);
  font:14px/1.55 var(--font-body);padding:var(--s5) var(--s4) var(--s6)}
.wrap{max-width:1080px;margin:0 auto;display:flex;flex-direction:column;gap:var(--s4)}
.card{background:var(--panel);border:1px solid var(--line);border-radius:12px;
  padding:var(--s4) var(--s5);min-width:0}
.eyebrow{font:600 11px/1 var(--font-disp);letter-spacing:.14em;text-transform:uppercase;
  color:var(--faint);margin:0 0 var(--s3)}
/* --- entete --- */
header{display:flex;align-items:center;gap:var(--s4);flex-wrap:wrap;
  position:sticky;top:0;z-index:5;background:var(--bg);padding-bottom:var(--s1)}
.word{font:700 20px/1.1 var(--font-disp);letter-spacing:-.01em}
.word em{font-style:normal;color:var(--acc)}
header .sub{color:var(--dim);font-size:12.5px}
.top-r{margin-left:auto;display:flex;align-items:center;gap:var(--s3)}
.live{display:inline-flex;align-items:center;gap:6px;font:500 11px/1 var(--font-disp);
  color:var(--faint);letter-spacing:.06em}
.live i{width:7px;height:7px;border-radius:50%;background:var(--acc);animation:pulse 2.4s var(--ease) infinite}
.clock{font:600 13px/1 var(--font-disp);color:var(--dim);font-variant-numeric:tabular-nums}
@keyframes pulse{50%{opacity:.3}}
/* --- grille --- */
.grid{display:grid;gap:var(--s4);grid-template-columns:minmax(0,380px) minmax(0,1fr)}
.grid2{display:grid;gap:var(--s4);grid-template-columns:minmax(0,2fr) minmax(0,3fr)}
@media (max-width:900px){.grid,.grid2{grid-template-columns:1fr}}
/* --- phase --- */
.phase{font:600 26px/1.15 var(--font-disp);letter-spacing:-.01em;margin:0 0 var(--s3);
  min-height:30px}
.badge{display:inline-block;padding:3px 10px;border-radius:999px;font:600 11.5px/1.3 var(--font-disp);
  letter-spacing:.04em;border:1px solid var(--acc);color:var(--acc);background:var(--acc-soft)}
.badge.c2{border-color:var(--warn);color:var(--warn);background:var(--warn-soft)}
.badge.c9{border-color:var(--bad);color:var(--bad);background:var(--bad-soft)}
.err{margin-top:var(--s3);padding:var(--s2) var(--s3);border-radius:8px;font-size:13px;
  color:var(--bad);background:var(--bad-soft);border:1px solid var(--bad)}
.err small{display:block;color:var(--dim);margin-top:2px}
/* --- lampes --- */
.lamps{display:flex;flex-direction:column;gap:var(--s2);margin:var(--s4) 0 0;
  padding:0;list-style:none}
.lamp{display:flex;align-items:center;gap:var(--s3);padding:var(--s2) var(--s3);
  border-radius:9px;background:var(--raised);border:1px solid var(--line)}
.dot{width:11px;height:11px;border-radius:50%;flex:none;background:var(--faint)}
.dot.green{background:var(--acc);box-shadow:0 0 10px var(--acc)}
.dot.red{background:var(--bad);box-shadow:0 0 8px var(--bad-soft)}
.dot.yellow{background:var(--warn);box-shadow:0 0 10px var(--warn);animation:pulse 1.1s infinite}
.lamp b{font-weight:600;flex:none}
.lamp small{color:var(--dim);font-size:12.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
/* --- actions --- */
.actions{display:flex;gap:var(--s2);flex-wrap:wrap;margin-top:var(--s4)}
button{background:var(--raised);color:var(--tx);border:1px solid var(--line);
  border-radius:8px;padding:9px 14px;font:600 13px/1 var(--font-body);cursor:pointer;
  transition:border-color .15s var(--ease),background .15s var(--ease),transform 90ms var(--ease)}
button:hover:not(:disabled){border-color:var(--faint)}
button:active:not(:disabled){transform:scale(.98)}
button:focus-visible{outline:2px solid var(--acc);outline-offset:2px}
button:disabled{opacity:.4;cursor:not-allowed}
button.primary{background:var(--acc);border-color:var(--acc);color:var(--acc-ink)}
button.primary:hover:not(:disabled){filter:brightness(1.08)}
button.danger{color:var(--bad);border-color:var(--line)}
button.danger:hover:not(:disabled){border-color:var(--bad);background:var(--bad-soft)}
/* --- mesures --- */
.metrics{display:grid;grid-template-columns:repeat(auto-fit,minmax(120px,1fr));gap:var(--s3)}
.metrics>div{background:var(--raised);border:1px solid var(--line);border-radius:9px;
  padding:var(--s2) var(--s3);min-width:0}
.metrics small{display:block;color:var(--faint);font-size:11px;letter-spacing:.06em;text-transform:uppercase}
.metrics b{font:700 20px/1.2 var(--font-disp);font-variant-numeric:tabular-nums}
.metrics .u{font:400 12px var(--font-body);color:var(--dim)}
.bar{height:4px;background:var(--raised);border-radius:4px;overflow:hidden;margin-top:var(--s3)}
.bar i{display:block;height:100%;background:var(--acc);transition:width .4s var(--ease)}
#chart{width:100%;height:120px;margin-top:var(--s3);display:block}
.legend{display:flex;gap:var(--s4);align-items:center;font-size:12px;color:var(--dim);
  margin-top:var(--s2);flex-wrap:wrap}
.sw{display:inline-block;width:12px;height:3px;border-radius:2px;vertical-align:middle;margin-right:5px}
.sw-acc{background:var(--acc)}.sw-warn{background:var(--warn)}
.note{margin-left:auto;font-variant-numeric:tabular-nums}
.who{display:block;color:var(--faint);font-size:12px;margin-top:var(--s2)}
/* --- sequence --- */
.steps{list-style:none;margin:0;padding:0}
.steps li{position:relative;display:flex;gap:var(--s3);padding:var(--s2) 0 var(--s2) 34px;align-items:flex-start}
.steps li:not(:last-child)::before{content:"";position:absolute;left:9px;top:30px;bottom:-8px;
  width:2px;background:var(--line)}
.mark{position:absolute;left:0;top:8px;width:20px;height:20px;border-radius:50%;
  border:2px solid var(--faint);display:grid;place-items:center;font:700 10.5px/1 var(--font-disp);
  background:var(--panel)}
.mark.done{border-color:var(--acc);background:var(--acc);color:var(--acc-ink)}
.mark.failed{border-color:var(--bad);background:var(--bad);color:var(--panel)}
.mark.running{border-color:var(--warn);border-top-color:transparent;animation:spin .8s linear infinite}
.mark.skipped{border-color:var(--faint);opacity:.5}
.mark.pending{opacity:.35}
@keyframes spin{to{transform:rotate(360deg)}}
.steps .t{flex:1;min-width:0}
.steps .t b{font-weight:600}
.steps .t small{display:block;color:var(--dim);font-size:12.5px}
.steps .d{color:var(--faint);font-size:12px;font-variant-numeric:tabular-nums;flex:none}
.empty{color:var(--dim);font-size:13px}
.empty small{display:block;color:var(--faint);margin-top:2px}
/* --- historique --- */
.hist{list-style:none;margin:0;padding:0}
.hist li{display:flex;gap:var(--s3);align-items:baseline;padding:7px 0;
  border-top:1px solid var(--line);font-size:13px}
.hist li:first-child{border-top:0}
.hist time{color:var(--dim);font-variant-numeric:tabular-nums;font-size:12px}
.hist .kind{font-weight:600;flex:none}
.hist .meta{color:var(--dim);font-size:12px}
.hist .e{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--bad);font-size:12px}
.ok{color:var(--acc);font-weight:700}.ko{color:var(--bad);font-weight:700}
/* --- journal --- */
.log{max-height:220px;overflow:auto;font:12px/1.7 var(--font-mono)}
.log div{padding:3px 0;border-top:1px solid var(--line);display:flex;gap:var(--s3)}
.log div:first-child{border-top:0}
.log time{color:var(--faint);flex:none;font-variant-numeric:tabular-nums}
.log span{min-width:0;overflow-wrap:anywhere}
/* --- animations d'entree --- */
.card{animation:enter .15s var(--ease) both}
@keyframes enter{from{opacity:0;transform:translateY(4px)}}
@media (prefers-reduced-motion:reduce){
  *,*::before,*::after{animation:none !important;transition:none !important}
}
</style></head><body><div class="wrap">

<header>
  <div>
    <div class="word">Safe<em>Loading</em></div>
    <div class="sub">partage de GPU entre Strata, Basalt et ComfyUI</div>
  </div>
  <div class="top-r">
    <span class="live"><i></i>live · 1,5 s</span>
    <span id="clock" class="clock"></span>
    <button id="bt" title="Basculer le thème">Clair</button>
  </div>
</header>

<div class="grid">
<section class="card">
  <p class="eyebrow">Qui tient la GPU</p>
  <div class="phase" id="phase">Strata tient la GPU</div>
  <span class="badge" id="badge">—</span>
  <div class="err" id="err" hidden></div>
  <ul class="lamps">
    <li class="lamp"><i class="dot" id="ds"></i><b>Strata</b><small id="ms">—</small></li>
    <li class="lamp"><i class="dot" id="db"></i><b>Basalt</b><small id="mb">—</small></li>
    <li class="lamp"><i class="dot" id="dc"></i><b>ComfyUI</b><small id="mc">—</small></li>
  </ul>
  <div class="actions">
    <button class="primary" id="bA">Acquire — images</button>
    <button id="bR">Release — texte</button>
    <button id="bH" title="Charge ou recharge le modèle déclaré par Basalt">Hotload Basalt</button>
    <button class="danger" id="bK" title="Tue ComfyUI de force puis rend la GPU au provider précédent">⚠ Coupe ComfyUI</button>
    <button class="danger" id="bS">Arrêter</button>
  </div>
</section>

<section class="card">
  <p class="eyebrow">Mesures</p>
  <div class="metrics" id="m"></div>
  <div class="bar"><i id="barS" style="width:0"></i></div>
  <canvas id="chart" width="940" height="120"></canvas>
  <div class="legend">
    <span><i class="sw sw-acc"></i>VRAM utilisée</span>
    <span><i class="sw sw-warn"></i>Charge GPU</span>
    <span id="chartnote" class="note"></span>
  </div>
  <small class="who" id="who">—</small>
</section>
</div>

<section class="card">
  <p class="eyebrow">Séquence en cours</p>
  <ul class="steps" id="steps"></ul>
  <div class="bar"><i id="bar" style="width:0"></i></div>
</section>

<div class="grid2">
<section class="card">
  <p class="eyebrow">Dernières séquences</p>
  <ul class="hist" id="hist"></ul>
</section>

<section class="card">
  <p class="eyebrow">Journal</p>
  <div class="log" id="log"></div>
</section>
</div>

</div>
<script>
const $=id=>document.getElementById(id);
const hhmm=s=>new Date(s*1000).toLocaleTimeString('fr-FR');
const esc=s=>String(s??'').replace(/[&<>]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;'}[c]));

// Theme : stocke dans l'etat, applique au document, persiste.
const root=document.documentElement;
function applyTheme(t){root.dataset.theme=t;localStorage.setItem('safeload-theme',t);
  $('bt').textContent=t==='light'?'Sombre':'Clair';}
applyTheme(localStorage.getItem('safeload-theme')||
  (matchMedia('(prefers-color-scheme: light)').matches?'light':'dark'));
$('bt').onclick=()=>applyTheme(root.dataset.theme==='light'?'dark':'light');

async function post(p){
  const r=await fetch(p,{method:'POST'});
  return r.json();
}
$('bA').onclick=async e=>{e.target.disabled=true;await post('/api/acquire');refresh();};
$('bR').onclick=async e=>{e.target.disabled=true;await post('/api/release');refresh();};
$('bH').onclick=async e=>{e.target.disabled=true;await post('/api/basalt/hotload');refresh();};
$('bS').onclick=async e=>{if(!confirm('Arrêter SafeLoad ? (la GPU sera rendue au provider précédent)'))return;e.target.disabled=true;await post('/api/release');await post('/api/stop');};
$('bK').onclick=async e=>{if(!confirm('Couper ComfyUI de force ? La GPU sera rendue au provider précédent.'))return;e.target.disabled=true;const r=await post('/api/panic');await refresh();e.target.disabled=false;e.target.textContent=r.ok?'⚠ Coupe ComfyUI':'⚠ Échec — réessayer';};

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
const cssv=n=>getComputedStyle(root).getPropertyValue(n).trim();
function drawChart(){
  const c=$('chart'),x=c.getContext('2d');
  const w=c.width,h=c.height;
  x.clearRect(0,0,w,h);
  x.strokeStyle=cssv('--line');x.lineWidth=1;x.beginPath();
  for(let i=1;i<4;i++){const y=h*i/4;x.moveTo(0,y);x.lineTo(w,y);}x.stroke();
  const line=(arr,color)=>{
    if(arr.length<2)return;
    x.strokeStyle=color;x.lineWidth=2;x.beginPath();
    arr.forEach((v,i)=>{
      const px=i/(HIST_MAX-1)*w, py=h-1-Math.max(0,Math.min(100,v))/100*(h-6);
      i?x.lineTo(px,py):x.moveTo(px,py);});
    x.stroke();
  };
  line(hist.vram,cssv('--acc'));
  line(hist.util,cssv('--warn'));
}

async function refresh(){
  let d;
  try{ d=await (await fetch('/api/state')).json(); }catch(e){ return; }
  $('ds').className='dot '+d.lights.strata;
  $('db').className='dot '+(d.lights.basalt||'red');
  $('dc').className='dot '+d.lights.comfyui;
  $('ms').textContent=d.strata?.state?.reachable?((d.strata.state.instances||[])
      .map(i=>i.model).join(', ')||'aucun modèle chargé'):'invisible';
  $('mb').textContent=d.basalt?.state?.reachable?((d.basalt.state.loaded?(d.basalt.state.model||'modèle chargé'):(d.basalt.state.loading?'chargement…':'aucun modèle chargé'))+(d.basalt.state.in_flight?' · '+d.basalt.state.in_flight+' req':'')):'invisible';
  $('mc').textContent=d.comfyui.alive?(d.comfyui.device||'répond')+' · pid '+(d.comfyui.pid||'—'):'arrêté';
  $('phase').textContent=d.phase_label;
  $('badge').className='badge c'+d.code;
  $('badge').textContent='code '+d.code;
  $('err').hidden=!d.last_error;
  $('err').innerHTML=d.last_error?esc(d.last_error)+'<small>Débloquer la cause, puis relancer Release pour rendre la GPU.</small>':'';
  const g=d.gpu;
  $('m').innerHTML=g?`
    <div><small>VRAM</small><b>${(g.used_mib/1024).toFixed(1)}</b><span class="u"> / ${(g.total_mib/1024).toFixed(0)} Go</span></div>
    <div><small>Libre</small><b>${(g.free_mib/1024).toFixed(1)}</b><span class="u"> Go</span></div>
    <div><small>Charge GPU</small><b>${g.util_pct}</b><span class="u"> %</span></div>
    <div><small>Température</small><b>${g.temp_c}</b><span class="u"> °C</span></div>
    <div><small>Puissance</small><b>${g.power_w}</b><span class="u"> W</span></div>
    <div><small>RAM libre</small><b>${(d.ram.free_mib/1024).toFixed(1)}</b><span class="u"> Go</span></div>`:'';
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
    '<li><div class="empty"><b>Aucune séquence en cours</b><small>Acquire décharge les providers texte pour ComfyUI ; Release et Hotload Basalt rendent la carte au provider texte.</small></div></li>';
  if(run){const [done,total]=progress(run);$('bar').style.width=(total?done/total*100:0)+'%';}
  else $('bar').style.width='0';

  $('hist').innerHTML=(d.history||[]).map(r=>{
    const [done,total]=progress(r);
    return `<li><span class="${r.ok?'ok':'ko'}">${r.ok?'✓':'✕'}</span>
      <span class="kind">${({acquire:'Acquire',release:'Release',hotload:'Hotload Basalt'})[r.kind]||r.kind}</span>
      <span class="meta">${hhmm(r.started)} · ${done}/${total} étapes · ${(r.finished-r.started)}s</span>
      ${r.error?`<span class="e">${esc(r.error)}</span>`:''}
      </li>`;}).join('')||'<li class="empty">Aucune séquence pour l\'instant</li>';

  $('log').innerHTML=(d.events||[]).map(e=>
    `<div><time>${hhmm(e.ts)}</time><span>${esc(e.msg)}</span></div>`).join('');

  $('clock').textContent=new Date().toLocaleTimeString('fr-FR');
  const busy=!!d.busy;
  $('bA').disabled=busy;$('bR').disabled=busy;$('bH').disabled=busy;
}
function progress(run){
  const total=run.steps.length;
  const done=run.steps.filter(s=>['done','failed','skipped'].includes(s.state)).length;
  return [done,total];
}
refresh();setInterval(refresh,1500);
</script></body></html>"#;