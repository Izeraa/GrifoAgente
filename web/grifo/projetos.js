const $=id=>document.getElementById(id);
let active=null, currentDir="", currentFiles=[];
async function api(url,options={}){const r=await fetch(url,{headers:{"Content-Type":"application/json"},...options});const d=await r.json();if(!r.ok||d.success===false)throw new Error(d.message||"Falha na operação.");return d;}
function status(message,error=false){$("status").textContent=message;$("status").className=error?"error":"ok";}
function el(tag,cls,text){const n=document.createElement(tag);if(cls)n.className=cls;if(text!==undefined)n.textContent=text;return n;}
async function loadProjects(){const data=await api("/api/projects");const host=$("project-list");host.replaceChildren();for(const p of data.projects){const b=el("button","project-card"+(active?.id===p.id?" selected":""));b.append(el("strong","",p.name),el("small","",p.file_count+" arquivos · "+p.symbol_count+" símbolos"));b.addEventListener("click",()=>openProject(p));host.append(b);}if(!data.projects.length)host.append(el("p","muted","Nenhum projeto cadastrado ainda."));}
async function openProject(p){active=p;currentDir="";$("active-name").textContent=p.name;$("refresh").disabled=false;$("preview").replaceChildren(el("p","muted","Escolha uma pasta ou arquivo."));$("preview-title").textContent="Leitura";await loadProjects();await browse();}
async function browse(){if(!active)return;const d=await api(`/api/projects/${active.id}/files?directory=${encodeURIComponent(currentDir)}`);currentFiles=d.files||[];$("folders").replaceChildren();$("files").replaceChildren();for(const f of d.folders||[]){const b=el("button","item folder","📁 "+f);b.addEventListener("click",()=>{currentDir=currentDir?currentDir+"/"+f:f;browse();});$("folders").append(b);}if(currentDir){const up=el("button","item","↰ ..");up.addEventListener("click",()=>{currentDir=currentDir.split("/").slice(0,-1).join("/");browse();});$("folders").prepend(up);}for(const f of currentFiles){const name=f.path.split("/").pop();const b=el("button","item file","📄 "+name);b.title=f.path;b.addEventListener("click",()=>readFile(f));$("files").append(b);}if(!$("folders").children.length)$("folders").append(el("p","muted","Sem subpastas nesta coluna."));if(!$("files").children.length)$("files").append(el("p","muted","Nenhum arquivo nesta pasta."));renderCrumbs();$("project-meta").textContent=`${active.file_count} arquivos · ${active.symbol_count} símbolos · ${active.total_bytes} bytes de texto indexado`;}
function renderCrumbs(){const host=$("crumbs");host.replaceChildren();const root=el("button","crumb","Projeto");root.onclick=()=>{currentDir="";browse();};host.append(root);let acc="";for(const part of currentDir.split("/").filter(Boolean)){acc=acc?acc+"/"+part:part;const path=acc;const b=el("button","crumb","› "+part);b.onclick=()=>{currentDir=path;browse();};host.append(b);}}
async function readFile(file){
  $("preview-title").textContent=file.path;
  $("preview").replaceChildren(el("p","muted","Carregando arquivo…"));
  try {
    const d=await api(`/api/projects/${active.id}/file?path=${encodeURIComponent(file.path)}`);
    const pre=el("pre","code"); pre.textContent=d.content;
    const send=el("button","send-ai","Enviar este arquivo à IA ↗"); send.disabled=true;
    $("preview").replaceChildren(el("div","file-meta",`${d.line_count} linhas · SHA-256 ${d.sha256.slice(0,16)}…`),send,pre);
    const sym=await api(`/api/projects/${active.id}/symbols?path=${encodeURIComponent(file.path)}`);
    const section=el("section","symbols"); section.append(el("h4","","Símbolos encontrados"));
    if(!sym.symbols.length) section.append(el("p","muted","Nenhuma declaração reconhecida pelo indexador atual."));
    for(const item of sym.symbols) section.append(el("div","symbol",`${item.kind} · ${item.name} · linha ${item.line}`));
    $("preview").append(section); send.disabled=false;
    send.addEventListener("click",()=>{
      const nl=String.fromCharCode(10);
      const excerpt=d.content.length>14000?d.content.slice(0,14000)+nl+nl+"[Conteúdo truncado na interface; peça à IA para ler o restante por trechos.]":d.content;
      const prompt=[
        `Analise este arquivo do projeto "${active.name}".`,
        `Caminho absoluto: ${active.root_path}/${file.path}`,
        `SHA-256: ${d.sha256}`,
        "",
        "Símbolos indexados:",
        sym.symbols.map(x=>`${x.kind} ${x.name} (linha ${x.line})`).join(", ") || "Nenhum reconhecido.",
        "",
        "Conteúdo:",
        "```",
        excerpt,
        "```",
        "",
        "Explique a função do arquivo e suas funções principais. Não presuma relações que não estejam comprovadas."
      ].join(nl);
      sessionStorage.setItem("grifo:prefill",prompt);
      window.location.href="grifo.html";
    });
  } catch(e) { $("preview").replaceChildren(el("p","error",e.message)); }
}
$("create-form").addEventListener("submit",async e=>{e.preventDefault();const name=$("project-name").value.trim(),path=$("project-path").value.trim();status("Lendo arquivos e criando índices…");try{const d=await api("/api/projects",{method:"POST",body:JSON.stringify({name,path})});status(`Projeto criado: ${d.files} arquivos e ${d.symbols} símbolos. ${d.truncated?"A leitura atingiu um limite de segurança.":""}`);$("project-name").value="";await loadProjects();const list=await api("/api/projects");const p=list.projects.find(x=>x.id===d.project_id);if(p)await openProject(p);}catch(err){status(err.message,true);}});
$("refresh").addEventListener("click",async()=>{if(!active)return;status("Atualizando diferenças e índices…");try{const d=await api(`/api/projects/${active.id}/refresh`,{method:"POST"});status(`Leitura atualizada: ${d.files} arquivos e ${d.symbols} símbolos.`);await loadProjects();const list=await api("/api/projects");active=list.projects.find(x=>x.id===active.id)||active;await browse();}catch(e){status(e.message,true);}});
loadProjects().catch(e=>status(e.message,true));