const $=s=>document.querySelector(s);
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const inst=(svg,id)=>svg.replace(/\bid="([^"]+)"/g,`id="$1_${id}"`).replace(/url\(#([^)]+)\)/g,`url(#$1_${id})`).replace(/href="#([^"]+)"/g,`href="#$1_${id}"`);

/* ---------- API: 1 arquivo .sqlite por subprojeto (pasta trees/ no servidor Rust) ---------- */
async function api(path,opt){
  const r=await fetch(path,opt&&{...opt,headers:{'Content-Type':'application/json'}}),j=await r.json().catch(()=>({}));
  if(!r.ok||j.success===false)throw new Error(j.message||'Erro '+r.status);return j;
}
const T=n=>'/api/trees/'+encodeURIComponent(n), body=o=>JSON.stringify(o);
const status=m=>{$('#msg').textContent=m};
let newType='contains',names=[],page=null,sel=null,mode=null,timer,seq=0;
let connectionMode=null,connectionStart=null,arrowStyle='directed',connectionDomain='logical';
const nid=()=>++seq;
function fromServer(name,g){
  const m=g.meta||{};
  (g.nodes||[]).forEach(n=>seq=Math.max(seq,n.id));(g.arrows||[]).forEach(a=>seq=Math.max(seq,a.id));
  return{name,project:m.project||rootDir||(m.parent?m.parent:name),style:m.style||'u',view:m.view||{x:200,y:60,z:1},prefix:m.prefix||[],parent:m.parent||null,
    nodes:(g.nodes||[]).map(n=>({...n,t:SHAPES[n.shape]?n.shape:'Archives',idx:[0,1,2,3,4].map(i=>(n.idx||[])[i]||'')})),
    edges:(g.arrows||[]).map(a=>({id:a.id,from:a.from_node_id,to:a.to_node_id,type:a.arrow_type,label:a.label||'',
    arrow_style:a.arrow_style||'directed',vector_magnitude:a.vector_magnitude??null,
    vector_direction:a.vector_direction??null,vector_sense:a.vector_sense??null,
    connection_domain:a.connection_domain||'logical'}))};
}
const toServer=p=>({meta:{project:p.project||rootDir||p.name,style:p.style,view:p.view,prefix:p.prefix||[],parent:p.parent||null},
  nodes:p.nodes.map(n=>({...n,...(typeof displayMode!=='undefined'&&displayMode==='graph'&&graphSnapshot&&graphSnapshot.has(n.id)?graphSnapshot.get(n.id):{}),shape:n.t,node_type:n.t=='Archives'?'file':'directory',link:n.link||null})),
  arrows:p.edges.map(e=>({id:e.id,from_node_id:e.from,to_node_id:e.to,arrow_type:e.type||'depends_on',label:e.label||null,
    arrow_style:e.arrow_style||'directed',vector_magnitude:e.vector_magnitude??null,
    vector_direction:e.vector_direction??null,vector_sense:e.vector_sense??null,
    connection_domain:e.connection_domain||'logical'}))});
function flush(){
  clearTimeout(timer);if(!page)return Promise.resolve();
  return api(T(page.name),{method:'PUT',body:body(toServer(page))}).then(()=>status('Salvo ✓')).catch(e=>status('Erro ao salvar: '+e.message));
}
const sv=()=>{clearTimeout(timer);timer=setTimeout(flush,400)};
const node=id=>page.nodes.find(n=>n.id==id);
function mkNode(t,x,y,w){const n={id:nid(),t,x,y,w:w||220,name:'',path:null,note:'',emoji:'',funcs:'',status:'em andamento',percent:0,idx:['','','','',''],color:''};n.h=n.w/SHAPES[t].ratio;return n}
async function openTree(name){
  await flush();page=fromServer(name,await api(T(name)));sel=null;
  try{localStorage.setItem('arv:cur',name)}catch{}
  render();
}
async function boot(){
  try{
    await loadTreePorts();
    try{rootDir=(await api('/api/config')).config.agent_folder||''}catch{}
    names=(await api('/api/trees')).trees;
    if(!names.length){await api('/api/trees',{method:'POST',body:body({name:'principal'})});names=['principal']}
    let cur;try{cur=localStorage.getItem('arv:cur')}catch{}
    await openTree(names.includes(cur)?cur:names[0]);
  }catch(e){status('Servidor indisponível: '+e.message)}
}

/* ---------- Render ---------- */
const els={};
function place(n){
  const d=els[n.id],z=SHAPES[n.t].z,pc=(a)=>`left:${a[0]*100}%;top:${a[1]*100}%;width:${a[2]*100}%;height:${a[3]*100}%`;
  d.style.cssText=`left:${n.x}px;top:${n.y}px;width:${n.w}px;height:${n.h}px`;d.title=n.link?'Subprojeto: '+n.link:'';
  const tx=d.querySelector('.tx');tx.style.cssText=pc(z.text)+`;font-size:${Math.max(7,Math.min(13,n.w*z.text[2]/18,n.h*z.text[3]/6))}px`;
  z.idx.forEach((a,i)=>d.querySelector('.ix'+i).style.cssText=pc(a)+`;font-size:${Math.max(6,Math.min(16,n.h*a[3]*.55,n.w*a[2]*.22))}px`);
  const bd=d.querySelector('.pc'),on=n.percent>0||n.status=='concluido';bd.hidden=!on;bd.textContent=on?(n.status=='concluido'?'✓ ':'')+n.percent+'%':'';bd.style.background=n.status=='concluido'?'#3fd68f':'#f2a33a';d.querySelector('.nm').textContent=n.name?emo(n)+' '+n.name:'';
  const t=d.querySelector('[data-l=Text]');if(t){if(t.dataset.f0===undefined)t.dataset.f0=t.style.fill;t.style.fill=n.color||t.dataset.f0}
}
function render(){
  $('#N').innerHTML='';for(const k in els)delete els[k];
  page.nodes.forEach(n=>{
    const d=document.createElement('div');d.className='node';d.dataset.id=n.id;els[n.id]=d;
    const portMarkup=Object.entries(TREE_PORTS).map(([layer,def])=>
      `<span class="tree-port ${def.direction} ${def.domain}" data-port-layer="${layer}" title="${layer}">${inst(TREE_PORT_SVGS[layer],n.id+'_'+layer)}</span>`
    ).join('');
    d.innerHTML=inst(SHAPES[n.t].svg,n.id)+portMarkup+'<textarea class="tx" spellcheck="false"></textarea>'+[0,1,2,3,4].map(i=>`<input class="ix${i}" spellcheck="false">`).join('')+'<div class="nm"></div><s class="pc" hidden></s><i class="rz"></i>';
    d.querySelector('.tx').value=n.funcs||'';d.querySelector('.tx').oninput=e=>{n.funcs=e.target.value;if(sel&&sel.k==='n'&&sel.id===n.id&&$('#ifuncs').value!==n.funcs)$('#ifuncs').value=n.funcs;sv()};
    n.idx.forEach((v,i)=>{const o=d.querySelector('.ix'+i);o.value=v;o.oninput=e=>{n.idx[i]=e.target.value;sv()}});
    d.addEventListener('focusout',e=>e.target.classList.remove('edit'));
    $('#N').appendChild(d);place(n);
  });
  $('#sty').value=page.style;view();edges();mark();tabs();
}
function view(){const v=page.view;$('#zl').textContent=Math.round(v.z*100)+'%';$('#world').style.transform=`translate(${v.x}px,${v.y}px) scale(${v.z})`}
function mark(){
  for(const id in els)els[id].classList.toggle('sel',!!sel&&sel.k=='n'&&sel.id==id);
  const n=sel&&sel.k=='n'?node(sel.id):null;
  $('#shp').disabled=$('#col').disabled=!n;$('#del').disabled=!sel;
  $('#sub').disabled=!(n&&n.t!='Archives');$('#up').disabled=!page.parent;fillInfo();
  if(n){$('#shp').value=n.t;$('#col').value=n.color||'#f2a718'}
  const ed=sel&&sel.k=='e'?page.edges.find(x=>x.id==sel.id):null;
  $('#aty').disabled=false;$('#alb').disabled=!ed;if(ed){newType=ed.type||'depends_on';arrowStyle=ed.arrow_style||(ed.type==='coexists'?'bidirectional':'directed');$('#aty').value=newType;$('#alb').value=ed.label||'';$('#arrowStyle').value=arrowStyle}
  document.querySelectorAll('.ed.e').forEach(p=>p.classList.toggle('sel',!!sel&&sel.k=='e'&&sel.id==p.dataset.id));
}
const port=(n,k,domain='logical')=>{
  const def=Object.values(TREE_PORTS).find(p=>p.direction===k&&p.domain===domain)
    ||Object.values(TREE_PORTS).find(p=>p.direction===k&&p.domain==='logical');
  return{x:n.x+(def.side==='right'?n.w:0),y:n.y+def.y*n.h};
};
function rnd(P,r){
  P=P.filter((p,i)=>!i||p[0]!=P[i-1][0]||p[1]!=P[i-1][1]);let d=`M${P[0]}`;
  for(let i=1;i<P.length-1;i++){const a=P[i-1],b=P[i],c=P[i+1],l1=Math.hypot(b[0]-a[0],b[1]-a[1]),l2=Math.hypot(c[0]-b[0],c[1]-b[1]),k=Math.min(r,l1/2,l2/2);
    d+=`L${b[0]+(a[0]-b[0])*k/l1},${b[1]+(a[1]-b[1])*k/l1}Q${b} ${b[0]+(c[0]-b[0])*k/l2},${b[1]+(c[1]-b[1])*k/l2}`}
  return d+`L${P[P.length-1]}`;
}
const TC={contains:'#8aa2c4',includes:'#38c8ff',calls:'#3fd68f',depends_on:'#f2a33a',coexists:'#c084fc',sibling:'#d6a6ff'};
function route(e){
  const a=node(e.from),b=node(e.to);if(!a||!b)return null;
  const domain=e.connection_domain||'logical';
  const p=port(a,'out',domain),q=port(b,'in',domain);p.y-=2;q.y+=1;
  if(page.style=='r')return{d:`M${p.x},${p.y}L${q.x},${q.y}`,x:(p.x+q.x)/2,y:(p.y+q.y)/2-6};
  const y=Math.max(p.y,q.y)+32;return{d:rnd([[p.x,p.y],[p.x,y],[q.x,y],[q.x,q.y]],14),x:(p.x+q.x)/2,y:y-6};
}
function edges(){
  $('#G').innerHTML=page.edges.map(e=>{
    const r=route(e);if(!r)return'';const c=TC[e.type]||TC.depends_on;
    const style=e.arrow_style||(e.type==='coexists'?'bidirectional':'directed');
    const markers=style==='sibling'?'marker-start="url(#bracket-start)" marker-end="url(#bracket-end)"':
      style==='bidirectional'?'marker-start="url(#ar-start)" marker-end="url(#ar)"':'marker-end="url(#ar)"';
    return`<path class="hit" data-id="${e.id}" d="${r.d}"/><path class="ed e" data-id="${e.id}" style="stroke:${c}" d="${r.d}" ${markers}/>`+(e.label?`<text class="lb" x="${r.x}" y="${r.y}">${esc(e.label)}</text>`:'');
  }).join('');
  mark();
}

/* ---------- Abas = subprojetos (cada um é um .sqlite) ---------- */
function tabs(){
  $('#tabs').innerHTML=names.map(n=>`<button class="tab ${page&&n==page.name?'on':''}" data-n="${esc(n)}">${esc(n)}${page&&n==page.name&&names.length>1?'<b data-x>×</b>':''}</button>`).join('')+'<button id="addp" title="Novo subprojeto">+</button>';
}
$('#tabs').onclick=async e=>{
  try{
    if(e.target.id=='addp'){
      const n=(prompt('Nome do novo subprojeto:')||'').trim();if(!n)return;
      await flush();await api('/api/trees',{method:'POST',body:body({name:n})});names=[...names,n].sort();return openTree(n);
    }
    const t=e.target.closest('.tab');if(!t)return;const n=t.dataset.n;
    if(e.target.dataset.x!==undefined){
      if(!confirm(`Excluir o subprojeto "${n}" e o arquivo .sqlite dele?`))return;
      clearTimeout(timer);page=null;await api(T(n),{method:'DELETE'});names=names.filter(x=>x!=n);return openTree(names[0]);
    }
    if(!page||n!=page.name)await openTree(n);
  }catch(err){status(err.message)}
};
$('#tabs').ondblclick=async e=>{
  const t=e.target.closest('.tab');if(!t||!page||t.dataset.n!=page.name)return;
  const to=(prompt('Novo nome do subprojeto:',page.name)||'').trim();if(!to||to==page.name)return;
  try{await flush();await api(T(page.name)+'/rename',{method:'POST',body:body({to})});names=names.map(x=>x==page.name?to:x).sort();page.name=to;tabs();status('Renomeado ✓')}
  catch(err){status(err.message)}
};

/* ---------- Interação ---------- */
const cv=$('#cv'),inz=(f,z)=>f[0]>=z[0]&&f[0]<=z[0]+z[2]&&f[1]>=z[1]&&f[1]<=z[1]+z[3];
const W=e=>{const r=cv.getBoundingClientRect(),v=page.view;return[(e.clientX-r.left-v.x)/v.z,(e.clientY-r.top-v.y)/v.z]};
const frac=(e,d)=>{const r=d.getBoundingClientRect();return[(e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height]};
function select(s){sel=s;mark()}
cv.addEventListener('pointerdown',e=>{
  if(e.target.matches('.edit'))return;
  const [wx,wy]=W(e),rz=e.target.closest('.rz'),d=e.target.closest('.node'),h=e.target.closest('.hit');
  if(d&&connectionMode){
    const n=node(d.dataset.id);select({k:'n',id:n.id});
    if(!connectionStart){connectionStart={id:n.id,mode:connectionMode,domain:connectionDomain};status(connectionMode==='out'?'Origem selecionada. Escolha o destino.':'Destino selecionado. Escolha a origem.');}
    else if(connectionStart.id!==n.id){
      const from=connectionStart.mode==='out'?connectionStart.id:n.id,to=connectionStart.mode==='out'?n.id:connectionStart.id;
      const domain=connectionStart.domain||'logical';
      const duplicate=page.edges.some(x=>{
        const same=(x.from==from&&x.to==to)||(newType==='coexists'&&x.type==='coexists'&&x.from==to&&x.to==from);
        return same&&x.type===newType&&(x.connection_domain||'logical')===domain;
      });
      if(!duplicate)page.edges.push({id:nid(),from,to,type:newType,label:'',arrow_style,connection_domain:domain});
      connectionStart=null;connectionMode=null;$('#connectIn').classList.remove('tool-active');$('#connectOut').classList.remove('tool-active');
      edges();sv();status(duplicate?'Essa relação já existe.':'Conexão criada ✓');
    }else status('Escolha outro elemento para completar a conexão.');
    e.preventDefault();return;
  }
  if(d){
    const n=node(d.dataset.id);select({k:'n',id:n.id});
    if(rz)mode={t:'rz',n,x:e.clientX,y:e.clientY,w:n.w,h:n.h};
    else if(e.target.closest('.tree-port')){
      const layer=e.target.closest('.tree-port').dataset.portLayer,def=TREE_PORTS[layer];
      if(def&&def.direction==='out'){mode={t:'link',n,domain:def.domain};cv.setPointerCapture(e.pointerId);e.preventDefault();return}
      status('Essa é uma porta de entrada. Inicie a ligação por uma porta de saída.');
    }
    else if(inz(frac(e,d),SHAPES[n.t].z.out))mode={t:'link',n,domain:connectionDomain};
    else mode={t:'mv',n,dx:wx-n.x,dy:wy-n.y};
  }else if(h)select({k:'e',id:h.dataset.id});
  else{select(null);mode={t:'pan',x:e.clientX-page.view.x,y:e.clientY-page.view.y}}
  if(mode)cv.setPointerCapture(e.pointerId);
});
cv.addEventListener('pointermove',e=>{
  if(!mode)return;const m=mode,[wx,wy]=W(e);
  if(m.t=='pan'){page.view.x=e.clientX-m.x;page.view.y=e.clientY-m.y;view()}
  else if(m.t=='mv'){m.n.x=Math.round(wx-m.dx);m.n.y=Math.round(wy-m.dy);place(m.n);edges()}
  else if(m.t=='rz'){const z=page.view.z,r=SHAPES[m.n.t].ratio;m.n.w=Math.max(70,m.w+(e.clientX-m.x)/z);
    m.n.h=e.shiftKey?m.n.w/r:Math.max(40,m.h+(e.clientY-m.y)/z);place(m.n);edges()}
  else if(m.t=='link'){const p=port(m.n,'out',m.domain||connectionDomain);$('#tmp').setAttribute('d',`M${p.x},${p.y}L${wx},${wy}`)}
});
cv.addEventListener('pointerup',e=>{
  const m=mode;mode=null;if(!m)return;
  if(m.t=='link'){
    $('#tmp').removeAttribute('d');
    const d=document.elementFromPoint(e.clientX,e.clientY)?.closest('.node'),t=d&&d.dataset.id;
    const domain=m.domain||connectionDomain;
    const duplicate=page.edges.some(x=>{
      const same=(x.from==m.n.id&&x.to==t)||(newType==='coexists'&&x.type==='coexists'&&x.from==t&&x.to==m.n.id);
      return same&&x.type===newType&&(x.connection_domain||'logical')===domain;
    });
    if(t&&t!=m.n.id&&!duplicate){page.edges.push({id:nid(),from:m.n.id,to:t,type:newType,label:'',arrow_style,connection_domain:domain});edges()}
  }
  sv();
});
cv.addEventListener('dblclick',e=>{
  const d=document.elementFromPoint(e.clientX,e.clientY)?.closest('.node');if(!d)return;
  const n=node(d.dataset.id),z=SHAPES[n.t].z,f=frac(e,d);let el=null;
  z.idx.forEach((a,i)=>{if(inz(f,a))el=d.querySelector('.ix'+i)});
  if(!el&&inz(f,z.text))el=d.querySelector('.tx');
  if(el){el.classList.add('edit');el.focus()}
});
cv.addEventListener('wheel',e=>{
  e.preventDefault();const v=page.view,r=cv.getBoundingClientRect(),z=Math.min(3,Math.max(.2,v.z*(e.deltaY<0?1.1:1/1.1))),k=z/v.z,mx=e.clientX-r.left,my=e.clientY-r.top;
  v.x=mx-(mx-v.x)*k;v.y=my-(my-v.y)*k;v.z=z;view();sv();
},{passive:false});
function zoomTo(z,mx,my){
  const v=page.view,r=cv.getBoundingClientRect();z=Math.min(3,Math.max(.2,z));
  if(mx===undefined){mx=r.width/2;my=r.height/2}
  const k=z/v.z;v.x=mx-(mx-v.x)*k;v.y=my-(my-v.y)*k;v.z=z;view();sv();
}
$('#zi').onclick=()=>zoomTo(page.view.z*1.25);
$('#zo').onclick=()=>zoomTo(page.view.z/1.25);
$('#zl').onclick=()=>zoomTo(1);
addEventListener('keydown',e=>{if(e.target.matches('input,textarea'))return;
  if(e.key=='+'||e.key=='=')zoomTo(page.view.z*1.25);else if(e.key=='-')zoomTo(page.view.z/1.25);else if(e.key=='0')zoomTo(1)});
function remove(){
  if(!sel)return;
  if(sel.k=='e')page.edges=page.edges.filter(x=>x.id!=sel.id);
  else{page.nodes=page.nodes.filter(n=>n.id!=sel.id);page.edges=page.edges.filter(x=>x.from!=sel.id&&x.to!=sel.id)}
  sel=null;sv();render();
}
addEventListener('keydown',e=>{if((e.key=='Delete'||e.key=='Backspace')&&!e.target.matches('input,textarea'))remove()});

/* ---------- Barra e paleta ---------- */
$('#shp').innerHTML=Object.entries(SHAPES).map(([k,s])=>`<option value="${k}">${s.name}</option>`).join('');
$('#pal').innerHTML=Object.entries(SHAPES).map(([k,s])=>`<div draggable="true" data-t="${k}">${inst(s.svg,'p'+k)}${s.name}</div>`).join('');
function add(t,x,y){const n=mkNode(t,x,y);page.nodes.push(n);sel={k:'n',id:n.id};sv();render()}
$('#pal').onclick=e=>{const d=e.target.closest('[data-t]');if(!d)return;const r=cv.getBoundingClientRect(),v=page.view;add(d.dataset.t,(r.width/2-v.x)/v.z-110,(r.height/2-v.y)/v.z-80)};
$('#pal').ondragstart=e=>e.dataTransfer.setData('t',e.target.dataset.t);
cv.ondragover=e=>e.preventDefault();
cv.ondrop=e=>{e.preventDefault();const t=e.dataTransfer.getData('t');if(!SHAPES[t])return;const[x,y]=W(e);add(t,x-110,y-60)};
$('#shp').onchange=e=>{const n=node(sel.id);n.t=e.target.value;n.h=n.w/SHAPES[n.t].ratio;sv();render()};
$('#col').oninput=e=>{const n=node(sel.id);n.color=e.target.value;place(n);sv()};
$('#del').onclick=remove;
$('#sty').onchange=e=>{page.style=e.target.value;edges();sv()};
$('#fit').onclick=()=>{
  if(!page.nodes.length)return;const r=cv.getBoundingClientRect();
  const x0=Math.min(...page.nodes.map(n=>n.x)),y0=Math.min(...page.nodes.map(n=>n.y)),x1=Math.max(...page.nodes.map(n=>n.x+n.w)),y1=Math.max(...page.nodes.map(n=>n.y+n.h+40));
  const z=Math.min(1.5,(r.width-80)/(x1-x0),(r.height-80)/(y1-y0));
  page.view={z,x:(r.width-(x1-x0)*z)/2-x0*z,y:(r.height-(y1-y0)*z)/2-y0*z};view();sv();
};
$('#exp').onclick=()=>{const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([JSON.stringify(toServer(page),null,1)],{type:'application/json'}));a.download=page.name+'.json';a.click()};
$('#imp').onclick=()=>$('#file').click();
$('#file').onchange=async e=>{
  try{const j=JSON.parse(await e.target.files[0].text());if(!Array.isArray(j.nodes))throw 0;
    if(!confirm(`Substituir o conteúdo de "${page.name}" pelo arquivo?`))return;
    page=fromServer(page.name,{...j,arrows:j.arrows||[]});sel=null;await flush();render();
  }catch{status('Arquivo inválido.')}
  e.target.value='';
};
$('#scan').onclick=async()=>{
  const sub=prompt('Subpasta da pasta autorizada para varrer (vazio = a pasta inteira):','');if(sub===null)return;
  try{const nm=page.name;await flush();
    const r=await api(T(nm)+'/scan'+(sub?'?path='+encodeURIComponent(sub):''),{method:'POST'});
    page=null;await openTree(nm);status(r.nodes+' itens importados');
  }catch(err){status(err.message)}
};
$('#aty').onchange=e=>{newType=e.target.value;if(newType==='sibling')arrowStyle='sibling';else if(newType==='coexists')arrowStyle='bidirectional';$('#arrowStyle').value=arrowStyle;const x=sel&&sel.k==='e'?page.edges.find(x=>x.id==sel.id):null;if(x){x.type=newType;x.arrow_style=arrowStyle;edges();sv()}};
$('#arrowStyle').onchange=e=>{arrowStyle=e.target.value;const x=sel&&sel.k==='e'?page.edges.find(x=>x.id==sel.id):null;if(x){x.arrow_style=arrowStyle;edges();sv()}};
function armConnection(which){
  connectionMode=connectionMode===which?null:which;connectionStart=null;
  $('#connectIn').classList.toggle('tool-active',connectionMode==='in');$('#connectOut').classList.toggle('tool-active',connectionMode==='out');
  status(connectionMode?(which==='in'?'Modo Entrada: selecione o destino primeiro.':'Modo Saída: selecione a origem primeiro.'):'Criação de conexão cancelada.');
}
$('#connectIn').onclick=()=>armConnection('in');$('#connectOut').onclick=()=>armConnection('out');
$('#connectionDomain').value=connectionDomain;
$('#connectionDomain').onchange=e=>{connectionDomain=e.target.value;status('Portas '+(connectionDomain==='genealogical'?'genealógicas':'lógicas')+' selecionadas.');};
$('#alb').oninput=e=>{const x=page.edges.find(x=>x.id==sel.id);x.label=e.target.value;edges();sv()};
/* ---------- Índices lógicos §: edição manual e sincronização do catálogo ---------- */
const isDir=n=>n.t!='Archives';
async function registerIndices(){
  if(!page)return;
  await flush();
  const entries=page.nodes.flatMap(n=>{
    const parts=n.idx.map(v=>String(v||'').trim());
    while(parts.length&&!parts[parts.length-1])parts.pop();
    if(!parts.length||parts.some(v=>!v))return [];
    return [{
      code:parts.join('.'),
      name:(n.name||'').trim()||'Componente sem nome',
      classification:isDir(n)?'system':'file',
      description:n.note||'',
      tree_node_id:n.id,
      path:n.path||null
    }];
  });
  try{
    const project=page.project||rootDir||page.name;
    const r=await api('/api/indices/maps/'+encodeURIComponent(page.name),{method:'PUT',body:body({project,entries})});
    status(r.distinct_indices+' índice(s) lógico(s), '+r.mapped_nodes+' associação(ões) registradas ✓');
  }catch(e){status('Erro ao registrar índices: '+e.message)}
}
async function openSub(){
  const n=sel&&sel.k=='n'&&node(sel.id);if(!n||!isDir(n))return;
  try{
    if(!n.link){
      const segs=n.idx.filter(x=>x&&x!='0');
      const guess=(n.name||'').trim().replace(/[^\p{L}\p{N}_ -]/gu,'')||'sub-'+segs.join('-');
      const nm=(prompt('Nome do .sqlite deste subprojeto:',guess)||'').trim();if(!nm)return;
      let created=true;
      try{await api('/api/trees',{method:'POST',body:body({name:nm})})}catch(e){if(/Já existe/.test(e.message))created=false;else throw e}
      if(created)await api(T(nm),{method:'PUT',body:body({nodes:[],arrows:[],meta:{prefix:segs,parent:page.name,project:page.project||rootDir||page.name}})});
      if(!names.includes(nm))names=[...names,nm].sort();
      n.link=nm;
    }
    await openTree(n.link);
  }catch(e){status(e.message)}
}
$('#num').onclick=registerIndices;
$('#sub').onclick=openSub;
$('#up').onclick=()=>page.parent&&names.includes(page.parent)&&openTree(page.parent).catch(e=>status(e.message));
$('#man').onclick=async()=>{try{await flush();const r=await api(T(page.name)+'/manifest');$('#mtxt').value=r.manifest;$('#mdlg').showModal()}catch(e){status(e.message)}};
$('#snd').onclick=async()=>{
  const goal=prompt('O que você quer implementar? (vazio = só avaliar o que falta no projeto)','');if(goal===null)return;
  try{
    await flush();
    const r=await api(T(page.name)+'/prompt?sub=1&goal='+encodeURIComponent(goal));
    sessionStorage.setItem('grifo:prefill',r.prompt);
    location.href='grifo.html';
  }catch(e){status(e.message)}
};
$('#mcopy').onclick=()=>{$('#mtxt').select();navigator.clipboard&&navigator.clipboard.writeText($('#mtxt').value);status('Copiado ✓')};
$('#mclose').onclick=()=>$('#mdlg').close();
/* ---------- Painel do item: local, arquivo, estado, % e análise por IA ---------- */
let rootDir='',infoFor=null;
const curN=()=>sel&&sel.k=='n'?node(sel.id):null, out=m=>{$('#iout').textContent=m};
const dirOf=p=>{if(!p)return'';const i=p.lastIndexOf('/');let d=i<0?'':p.slice(0,i);
  if(rootDir&&d==rootDir)return'';if(rootDir&&d.startsWith(rootDir+'/'))d=d.slice(rootDir.length+1);return d};
function emo(n){if(n.emoji)return n.emoji;if(n.t!='Archives')return'📁';const e=(n.name||'').split('.').pop().toLowerCase();
  return({rs:'🦀',toml:'📦',md:'📝',json:'🧾',js:'📜',py:'🐍',glsl:'🎨',spv:'🎨',vert:'🎨',frag:'🎨'})[e]||'📄'}
function fillInfo(force){
  const n=curN();$('#ihint').hidden=!!n;$('#iform').hidden=!n;if(!n){infoFor=null;$('#icode').textContent='';return}
  if(!force&&infoFor==n.id)return;infoFor=n.id;
  const c=n.idx.filter(Boolean);$('#icode').textContent=c.length?'§ '+c.join('.'):'(sem §)';
  $('#iloc').value=dirOf(n.path);$('#inm').value=n.name||'';$('#inote').value=n.note||'';
  $('#ist').value=n.status=='concluido'?'concluido':'em andamento';$('#ipc').value=n.percent||0;
  $('#ifuncs').value=n.funcs||'';
  $('#ian').disabled=n.t!='Archives';out('');
}
function pathEdit(){const n=curN();if(!n)return;const loc=$('#iloc').value.trim().replace(/\/+$/,''),nm=$('#inm').value.trim();
  n.name=nm;n.path=nm?(loc?loc+'/'+nm:nm):null;place(n);sv()}
$('#inote').oninput=e=>{const n=curN();if(n){n.note=e.target.value;sv()}};
$('#ifuncs').oninput=e=>{const n=curN();if(!n)return;n.funcs=e.target.value;const tx=els[n.id]?.querySelector('.tx');if(tx&&tx.value!==n.funcs)tx.value=n.funcs;sv()};
$('#iloc').oninput=pathEdit;$('#inm').oninput=pathEdit;
$('#ist').onchange=e=>{const n=curN();if(!n)return;n.status=e.target.value;if(n.status=='concluido')n.percent=100;fillInfo(true);place(n);sv()};
$('#ipc').oninput=e=>{const n=curN();if(!n)return;n.percent=Math.max(0,Math.min(100,+e.target.value||0));place(n);sv()};
$('#ipcb').onclick=()=>{const n=curN();if(!n)return;
  const L=(n.funcs||'').split('\n').map(x=>x.trim()).filter(Boolean),miss=L.filter(x=>/^[✗✘❌]/.test(x)).length;
  n.percent=L.length?Math.round(100*(L.length-miss)/L.length):0;n.status=n.percent>=100?'concluido':'em andamento';fillInfo(true);place(n);sv()};
$('#ian').onclick=async()=>{
  const n=curN();if(!n)return;if(!n.name)return out('Informe o nome do arquivo.');
  out('Analisando com a IA… (pode demorar em modelo pequeno)');$('#ian').disabled=true;
  try{
    await flush();
    const r=await api(T(page.name)+'/analyze',{method:'POST',body:body({node_id:n.id,path:n.path})});
    n.funcs=r.funcs;n.percent=r.percent;n.status=r.status;
    render();fillInfo(true);out(`${r.count} funções declaradas e gravadas no .sqlite ✓${r.truncated?' (arquivo grande: só o começo foi analisado)':''}`);
  }catch(e){out(e.message)}finally{$('#ian').disabled=false}
};
/* ---------- Estrutura .txt  <->  árvore ---------- */
const ICON_RE=/^(\p{Extended_Pictographic}(?:\uFE0F|\u200D\p{Extended_Pictographic}|\p{Emoji_Modifier})*\uFE0F?)\s*/u;
function parseTxtTree(text){
  const roots=[],stack=[],all=[];let last=null;
  for(const raw of text.replace(/\r/g,'').split('\n')){
    const m=raw.match(/^([\s│├└─┬┌┐┘┤┼|╰╭]*)([\s\S]*)$/),prefix=m[1],rest=m[2].trim();
    if(!rest)continue;
    const icon=(rest.match(ICON_RE)||[])[1]||'',connector=/[├└]/.test(prefix);
    const item=connector||(!!icon&&!prefix.includes('│'));
    if(!item){const t=rest.replace(/^[•\-*]\s*/,'').replace(/^[─\s]+|[─\s]+$/g,'');if(last&&t)last.note=(last.note+' '+t).trim().slice(0,600);continue}
    const cut=rest.indexOf('←'),head=(cut<0?rest:rest.slice(0,cut)).replace(ICON_RE,'').trim(),note=cut<0?'':rest.slice(cut+1).trim();
    const dir=/\/\s*$/.test(head)||/^(📁|📂)/.test(icon),name=head.replace(/\/+\s*$/,'').trim();
    if(!name)continue;
    const col=prefix.length;
    while(stack.length&&stack[stack.length-1].col>=col)stack.pop();
    const parent=stack.length?stack[stack.length-1]:null,it={col,name,dir,emoji:icon,note,parent,kids:[]};
    if(parent){parent.kids.push(it);parent.dir=true}else roots.push(it);
    stack.push(it);all.push(it);last=it;
  }
  return{roots,all};
}
function countTxt(){
  try{const r=parseTxtTree($('#ttxt').value);const d=r.all.filter(x=>x.dir).length;
    $('#tinfo').textContent=r.all.length?`${d} pastas e ${r.all.length-d} arquivos reconhecidos.`:'Nada reconhecido ainda.'}catch(e){$('#tinfo').textContent=e.message}
}
function makeFromTxt(){
  const {roots,all}=parseTxtTree($('#ttxt').value);if(!all.length)return status('Nada reconhecido no texto.');
  const inPath=!$('#troot').checked,used=new Set(page.nodes.map(n=>n.path).filter(Boolean));
  const offX=page.nodes.length?Math.max(...page.nodes.map(n=>n.x+n.w))+300:0;let leaf=0;
  const walk=(it,depth,parts,parentNode)=>{
    const shape=it.dir?(depth==0?'Folder':'Folder-Sub-Project'):'Archives',n=mkNode(shape,0,depth*320,220);
    n.name=it.name;n.emoji=it.emoji;n.note=it.note;
    const mine=(depth==0&&!inPath)?parts:[...parts,it.name];
    let path=mine.join('/')||null;if(path&&/[,\[(]| \/ /.test(it.name))path=null;
    if(path&&used.has(path)){let k=2;while(used.has(path+'#'+k))k++;path+='#'+k}
    if(path)used.add(path);n.path=path;page.nodes.push(n);
    if(parentNode)page.edges.push({id:nid(),from:parentNode.id,to:n.id,type:'contains',label:''});
    const xs=it.kids.map(k=>walk(k,depth+1,mine,n).x);
    n.x=Math.round(xs.length?xs.reduce((a,b)=>a+b,0)/xs.length:offX+(leaf++)*260);
    return n;
  };
  roots.forEach(r=>walk(r,0,[],null));
  $('#tdlg').close();numerate();$('#fit').click();
  status(`${all.length} itens criados a partir do .txt ✓`);
}
function toTxt(){
  const kids={},has=new Set(),seen=new Set();
  page.edges.filter(e=>e.type=='contains').forEach(e=>{(kids[e.from]=kids[e.from]||[]).push(e.to);has.add(e.to)});
  const pos=(a,b)=>a.x-b.x||a.y-b.y,lines=[];
  const label=n=>`${emo(n)} ${n.name||'(sem nome)'}${isDir(n)?'/':''}${n.note?'   ← '+n.note.replace(/\s+/g,' '):''}`;
  const rec=(n,prefix,last,root)=>{
    if(seen.has(n.id))return;seen.add(n.id);
    lines.push(root?label(n):prefix+(last?'└── ':'├── ')+label(n));
    const ch=(kids[n.id]||[]).map(node).filter(Boolean).sort(pos);
    ch.forEach((c,i)=>rec(c,root?'':prefix+(last?'    ':'│   '),i==ch.length-1,false));
  };
  page.nodes.filter(n=>!has.has(n.id)).sort(pos).forEach(r=>rec(r,'',true,true));
  return lines.join('\n')+'\n';
}
$('#txt').onclick=()=>{$('#tdlg').showModal();countTxt()};
$('#ttxt').oninput=countTxt;
$('#tclose').onclick=()=>$('#tdlg').close();
$('#tmake').onclick=makeFromTxt;
$('#tgen').onclick=()=>{$('#ttxt').value=toTxt();countTxt()};
$('#tfile').onclick=()=>$('#tpick').click();
$('#tpick').onchange=async e=>{const f=e.target.files[0];if(f){$('#ttxt').value=await f.text();countTxt()}e.target.value=''};
$('#tdl').onclick=()=>{const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([$('#ttxt').value||toTxt()],{type:'text/plain'}));a.download=page.name+'.txt';a.click()};

// ---------- Visão de grafo: mesmos nós e setas, sem outro banco ---------- 
let displayMode='tree', graphSnapshot=null, relationFocus=null;
function graphLayout(){
  const ids=new Set(page.nodes.map(n=>n.id)),adj=new Map(),incoming=new Map();
  for(const id of ids){adj.set(id,[]);incoming.set(id,0)}
  for(const e of page.edges){if(!ids.has(e.from)||!ids.has(e.to))continue;
    adj.get(e.from).push(e.to);adj.get(e.to).push(e.from);
    if(e.type!=='coexists')incoming.set(e.to,(incoming.get(e.to)||0)+1);
  }
  const seen=new Set(),levels=new Map();let component=0;
  const roots=page.nodes.slice().sort((a,b)=>(incoming.get(a.id)||0)-(incoming.get(b.id)||0)||a.id-b.id);
  for(const root of roots){if(seen.has(root.id))continue;
    const queue=[root.id];seen.add(root.id);levels.set(root.id,0);
    while(queue.length){const id=queue.shift(),depth=levels.get(id);
      for(const next of adj.get(id)||[])if(!seen.has(next)){seen.add(next);levels.set(next,depth+1);queue.push(next)}
    }
    component++;
  }
  const groups=new Map();
  for(const n of page.nodes){const d=levels.get(n.id)||0;if(!groups.has(d))groups.set(d,[]);groups.get(d).push(n)}
  const depths=[...groups.keys()].sort((a,b)=>a-b);
  depths.forEach(d=>groups.get(d).sort((a,b)=>a.id-b.id).forEach((n,i)=>{
    n.x=100+d*330;n.y=80+i*190;
  }));
  page.nodes.forEach(place);edges();
  status('Grafo organizado por conexões ✓');
}
function setDisplayMode(next){
  if(next===displayMode)return;
  if(next==='graph'){
    graphSnapshot=new Map(page.nodes.map(n=>[n.id,{x:n.x,y:n.y}]));
    displayMode='graph';document.body.classList.add('graph-mode');
    graphLayout();$('#graphMode').textContent='Voltar à árvore';
  }else{
    if(graphSnapshot)page.nodes.forEach(n=>{const p=graphSnapshot.get(n.id);if(p){n.x=p.x;n.y=p.y;place(n)}});
    graphSnapshot=null;displayMode='tree';document.body.classList.remove('graph-mode');
    edges();$('#graphMode').textContent='Ver grafo';status('Visualização em árvore ✓');
  }
  fitView();sv();
}
function fitView(){
  if(!page.nodes.length)return;
  const minX=Math.min(...page.nodes.map(n=>n.x)),minY=Math.min(...page.nodes.map(n=>n.y));
  const maxX=Math.max(...page.nodes.map(n=>n.x+n.w)),maxY=Math.max(...page.nodes.map(n=>n.y+n.h));
  const r=cv.getBoundingClientRect(),z=Math.min(1.25,Math.max(.2,Math.min((r.width-80)/(maxX-minX+120),(r.height-80)/(maxY-minY+120))));
  page.view.z=z;page.view.x=(r.width-(maxX-minX)*z)/2-minX*z;
  page.view.y=(r.height-(maxY-minY)*z)/2-minY*z;view();
}
function focusRelations(direction){
  if(!sel||sel.k!=='n')return status('Selecione um item primeiro.');
  const id=sel.id,related=new Set(),edgeIds=new Set();
  for(const e of page.edges){
    const match=direction==='in'?e.to==id:e.from==id;
    const mutual=e.type==='coexists'&&(e.from==id||e.to==id);
    if(match||mutual){edgeIds.add(String(e.id));related.add(match?e.from:e.to);if(mutual)related.add(e.from==id?e.to:e.from)}
  }
  relationFocus={node:id,nodes:related,edges:edgeIds};
  document.body.classList.toggle('focus-in',direction==='in');
  document.body.classList.toggle('focus-out',direction==='out');
  edges();
  status((direction==='in'?'Entradas':'Saídas')+': '+related.size+' conexão(ões).');
}
function clearRelationFocus(){
  relationFocus=null;document.body.classList.remove('focus-in','focus-out');edges();
}
$('#graphMode').onclick=()=>setDisplayMode(displayMode==='tree'?'graph':'tree');
$('#incoming').onclick=()=>focusRelations('in');
$('#outgoing').onclick=()=>focusRelations('out');
$('#clearRelations').onclick=clearRelationFocus;
const originalEdges=edges;
edges=function(){
  originalEdges();
  if(!relationFocus)return;
  document.querySelectorAll('#G .ed.e').forEach(p=>{
    const active=relationFocus.edges.has(p.dataset.id);
    p.classList.toggle('rel-active',active);p.classList.toggle('rel-muted',!active);
  });
  for(const id in els){
    const active=+id===relationFocus.node||relationFocus.nodes.has(+id);
    els[id].classList.toggle('rel-active',active);els[id].classList.toggle('rel-muted',!active);
  }
};
const originalMark=mark;
mark=function(){
  originalMark();
  const enabled=!!(sel&&sel.k==='n');
  $('#incoming').disabled=$('#outgoing').disabled=!enabled;
  $('#clearRelations').disabled=!relationFocus;
};
boot();
