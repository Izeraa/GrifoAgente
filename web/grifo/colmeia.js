'use strict';
/* Modo Colmeia — tela SVG de células, redes e conexões.
   Regras de interface (as mesmas do banco, ver docs/verdades/COLMEIA.md):
   - arrastar uma célula muda só a aparência (PUT .../layout); relações lógicas não mudam;
   - uma conexão nasce sem compartilhar nada; o usuário libera o que pode circular;
   - a Colmeia coordena conversas por célula e solicita execução ao Orquestrador compartilhado. */
const $ = s => document.querySelector(s);
const NS = 'http://www.w3.org/2000/svg';
const SVGT = new Set(['svg', 'g', 'path', 'polygon', 'text', 'circle', 'defs', 'marker', 'title']);

/* Cria elementos sem innerHTML: todo texto de usuário entra como nó de texto. */
function h(tag, attrs = {}, ...kids) {
  const e = SVGT.has(tag) ? document.createElementNS(NS, tag) : document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value') e.value = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (const c of kids.flat(Infinity)) {
    if (c === null || c === undefined || c === false) continue;
    e.append(c.nodeType ? c : document.createTextNode(String(c)));
  }
  return e;
}

const TIPOS = {
  envia: { cor: '#f2a33a', texto: 'envia', desc: 'A envia a B: A fornece informação ou resultado para B.' },
  recebe: { cor: '#3fd68f', texto: 'recebe', desc: 'A recebe de B: B fornece conteúdo para A.' },
  depende_de: { cor: '#ff6b6b', texto: 'depende de', desc: 'A aguarda uma etapa ou resultado de B (sem ciclos).' },
  revisa: { cor: '#a855f7', texto: 'revisa', desc: 'A analisa o trabalho produzido por B.' },
  colabora_com: { cor: '#4aa8ff', texto: 'colabora com', desc: 'A e B trabalham em conjunto (relação bilateral).' },
};
const COMPART = {
  nada: 'Nada circula (padrão)', mensagem: 'Mensagem específica', resumo: 'Resumo', artefato: 'Artefato',
  resultado: 'Resultado', referencia: 'Referência', selecao: 'Contexto selecionado',
};
const MODOS = { sem_ia: 'sem IA associada', single_ia: 'Single IA (uma IA em várias células)', chat: 'Chat (várias IAs)' };
const PALETA = ['#3fd68f', '#4aa8ff', '#f2a33a', '#ff6b6b', '#a855f7', '#e6c84a', '#4ad6d0', '#ff8ad8'];
const HEX = /^#[0-9a-f]{6}$/i;

const S = { ambs: [], providers: [], id: null, g: null, sel: null, conectar: false, origem: null, filtro: '', view: { x: 60, y: 40, z: 1 } };
let drag = null;

function status(texto, tipo = '') {
  const m = $('#msg');
  m.textContent = texto || '';
  m.className = tipo;
}
async function api(metodo, caminho, corpo) {
  const r = await fetch('/api/colmeia' + caminho, {
    method: metodo,
    headers: corpo ? { 'Content-Type': 'application/json' } : undefined,
    body: corpo ? JSON.stringify(corpo) : undefined,
  });
  const j = await r.json().catch(() => ({}));
  if (!r.ok || j.success === false) throw new Error(j.error || 'Erro ' + r.status);
  return j;
}
async function act(fn, ok) {
  try {
    const r = await fn();
    if (ok) status(ok, 'ok');
    return r;
  } catch (e) {
    status(e.message, 'bad');
    return undefined;
  }
}
const clip = (s, n) => (s.length > n ? s.slice(0, Math.max(1, n - 1)) + '…' : s);
const redeCor = (r, i) => (r.cor && HEX.test(r.cor) ? r.cor : PALETA[i % PALETA.length]);
const celula = id => S.g && S.g.celulas.find(c => c.id === id);
const conexao = id => S.g && S.g.conexoes.find(x => x.id === id);

function ask(label, valor = '') {
  return new Promise(resolve => {
    const d = $('#dlgAsk'), i = $('#askInput');
    $('#askLabel').textContent = label;
    i.value = valor;
    d.returnValue = '';
    const fim = () => { d.removeEventListener('close', fim); resolve(d.returnValue === 'ok' ? i.value.trim() : null); };
    d.addEventListener('close', fim);
    d.showModal();
    i.focus();
    i.select();
  });
}

/* ---------------- carga ---------------- */
async function loadAmbs(preferido) {
  try {
    const pr = await fetch('/api/providers');
    const pj = await pr.json();
    S.providers = pr.ok && Array.isArray(pj.providers) ? pj.providers.filter(p => p.enabled) : [];
  } catch { S.providers = []; }
  let lista = (await api('GET', '/ambientes')).ambientes;
  if (!lista.length) {
    await api('POST', '/ambientes', { nome: 'Minha Colmeia' });
    lista = (await api('GET', '/ambientes')).ambientes;
  }
  S.ambs = lista;
  let guardado = null;
  try { guardado = Number(localStorage.getItem('colmeia:amb')); } catch { /* sem storage */ }
  const alvo = [preferido, guardado, lista[0].id].find(id => lista.some(a => a.id === id));
  await openAmb(alvo);
}
async function openAmb(id) {
  S.id = id;
  S.sel = null; S.origem = null; S.conectar = false; S.filtro = '';
  try { localStorage.setItem('colmeia:amb', String(id)); } catch { /* sem storage */ }
  S.g = (await api('GET', '/ambientes/' + id));
  render();
  fit();
}
async function reload() {
  S.g = await api('GET', '/ambientes/' + S.id);
  S.ambs = (await api('GET', '/ambientes')).ambientes;
  if (S.sel && !(S.sel.k === 'c' ? celula(S.sel.id) : conexao(S.sel.id))) S.sel = null;
  if (S.filtro && !S.g.redes.some(r => String(r.id) === S.filtro)) S.filtro = '';
  render();
}

/* ---------------- desenho ---------------- */
function render() {
  renderBar();
  drawDefs();
  drawEdges();
  drawCells();
  renderPanel();
  $('#vazio').hidden = !S.g || S.g.celulas.length > 0;
  applyView();
}
function renderBar() {
  const amb = $('#amb');
  amb.replaceChildren(...S.ambs.map(a => h('option', { value: a.id }, `${a.nome} (${a.celulas})`)));
  amb.value = S.id;
  const f = $('#filtro');
  f.replaceChildren(h('option', { value: '' }, 'todas'), ...S.g.redes.map(r => h('option', { value: r.id }, r.nome)));
  f.value = S.filtro;
  for (const id of ['#ambRen', '#ambDel', '#celNova', '#conectar']) $(id).disabled = !S.g;
  $('#conectar').classList.toggle('on', S.conectar);
  $('#cv').classList.toggle('conectando', S.conectar);
}
function drawDefs() {
  $('#defs').replaceChildren(...Object.entries(TIPOS).map(([t, v]) =>
    h('marker', { id: 'mk-' + t, markerWidth: 9, markerHeight: 9, refX: 7, refY: 4.5, orient: 'auto-start-reverse', markerUnits: 'userSpaceOnUse', viewBox: '0 0 9 9' },
      h('path', { d: 'M0 0L9 4.5L0 9z', fill: v.cor }))));
}
const hexPts = (w, a) => [[.25 * w, 0], [.75 * w, 0], [w, a / 2], [.75 * w, a], [.25 * w, a], [0, a / 2]].map(p => p.join(',')).join(' ');

function drawCells() {
  const alvo = $('#cells');
  alvo.replaceChildren(...S.g.celulas.map(c => {
    const { x, y, largura: w, altura: a, cor } = c.layout;
    const sel = S.sel && S.sel.k === 'c' && S.sel.id === c.id;
    const fora = S.filtro && !c.redes.includes(Number(S.filtro));
    const dentro = S.filtro && !fora;
    const rIdx = S.g.redes.map((r, i) => [r, i]);
    const minhas = rIdx.filter(([r]) => c.redes.includes(r.id));
    const ativa = dentro ? rIdx.find(([r]) => String(r.id) === S.filtro) : null;
    const estilo = [cor && HEX.test(cor) ? 'fill:' + cor : '', ativa ? 'stroke:' + redeCor(...ativa) : ''].filter(Boolean).join(';');
    const ias = c.ias.map(i => i.rotulo).join(' · ');
    const limitePreview = Math.max(8, Math.floor(w / 12));
    const previaUsuario = clip(
      c.ultima_mensagem_usuario
        ? 'Você: ' + c.ultima_mensagem_usuario.replace(/\s+/g, ' ')
        : '💬 sem mensagem',
      limitePreview,
    );
    const previaIa = clip(
      c.ultima_mensagem_ia
        ? 'IA: ' + c.ultima_mensagem_ia.replace(/\s+/g, ' ')
        : (ias ? 'IA aguardando resposta' : 'sem IA associada'),
      limitePreview,
    );
    return h('g', {
      class: ['cell', c.estado === 'arquivada' && 'arq', sel && 'sel', S.origem === c.id && 'origem', fora && 'dim', dentro && 'rede'].filter(Boolean).join(' '),
      'data-id': c.id, transform: `translate(${x} ${y})`,
    },
      h('title', {}, c.titulo + (c.funcao ? ' — ' + c.funcao : '')),
      h('polygon', { class: 'hex', points: hexPts(w, a), style: estilo || null }),
      ...minhas.map(([r, i], k) => h('circle', { cx: w / 2 + (k - (minhas.length - 1) / 2) * 14, cy: a * .1, r: 4.5, fill: redeCor(r, i) }, h('title', {}, r.nome))),
      c.indice ? h('text', { class: 'ix', x: w / 2, y: a * .24 }, '§ ' + c.indice) : null,
      h('text', { class: 'ti', x: w / 2, y: a * .44 }, clip(c.titulo, Math.floor(w / 9))),
      c.funcao ? h('text', { class: 'fn', x: w / 2, y: a * .6 }, clip(c.funcao.split('\n')[0], Math.floor(w / 7))) : null,
      h('text', { class: 'chat-preview user chat-open', 'data-chat-open': true, x: w / 2, y: a * .69 }, previaUsuario,
        h('title', {}, c.ultima_mensagem_usuario || 'Abrir conversa da célula')),
      h('text', { class: 'chat-preview assistant chat-open', 'data-chat-open': true, x: w / 2, y: a * .79 }, previaIa,
        h('title', {}, c.ultima_mensagem_ia || ias || 'Abrir conversa da célula')),
    );
  }));
}

function trim(centro, c, rumo) {
  const dx = rumo.x - centro.x, dy = rumo.y - centro.y;
  const rx = c.layout.largura / 2 + 4, ry = c.layout.altura / 2 + 4;
  const t = 1 / Math.sqrt((dx / rx) ** 2 + (dy / ry) ** 2 || 1e-9);
  return { x: centro.x + dx * Math.min(t, 1), y: centro.y + dy * Math.min(t, 1) };
}
function drawEdges() {
  const pares = {};
  for (const x of S.g.conexoes) (pares[Math.min(x.origem_id, x.destino_id) + ':' + Math.max(x.origem_id, x.destino_id)] ||= []).push(x);
  const nos = [];
  for (const grupo of Object.values(pares)) {
    grupo.forEach((x, i) => {
      const a = celula(x.origem_id), b = celula(x.destino_id);
      if (!a || !b) return;
      const ca = { x: a.layout.x + a.layout.largura / 2, y: a.layout.y + a.layout.altura / 2 };
      const cb = { x: b.layout.x + b.layout.largura / 2, y: b.layout.y + b.layout.altura / 2 };
      // O desvio lateral usa um sentido canônico do par (menor id → maior id): assim duas
      // conexões em sentidos opostos entre as mesmas células saem uma de cada lado, sem se sobrepor.
      const [lo, hi] = a.id < b.id ? [ca, cb] : [cb, ca];
      const dx = hi.x - lo.x, dy = hi.y - lo.y, len = Math.hypot(dx, dy) || 1;
      const off = (i - (grupo.length - 1) / 2) * 30;
      const stag = (i - (grupo.length - 1) / 2) * 18; // escalona os rótulos do mesmo par
      const c = { x: (ca.x + cb.x) / 2 - (dy / len) * off * 2, y: (ca.y + cb.y) / 2 + (dx / len) * off * 2 };
      const p0 = trim(ca, a, c), p2 = trim(cb, b, c);
      const d = `M${p0.x} ${p0.y} Q${c.x} ${c.y} ${p2.x} ${p2.y}`;
      const mid = { x: .25 * p0.x + .5 * c.x + .25 * p2.x, y: .25 * p0.y + .5 * c.y + .25 * p2.y };
      const sel = S.sel && S.sel.k === 'x' && S.sel.id === x.id;
      const fora = S.filtro && !(a.redes.includes(Number(S.filtro)) && b.redes.includes(Number(S.filtro)));
      const rotulo = TIPOS[x.tipo].texto + (x.compartilha !== 'nada' ? ' · ' + x.compartilha : '') + (x.rotulo ? ' — ' + x.rotulo : '');
      nos.push(h('g', { class: ['edge', sel && 'sel', fora && 'dim'].filter(Boolean).join(' '), 'data-id': x.id },
        h('path', { class: 'ln t-' + x.tipo, d, 'marker-end': `url(#mk-${x.tipo})`, 'marker-start': x.bilateral ? `url(#mk-${x.tipo})` : null }),
        h('path', { class: 'hit', d }),
        h('text', { class: 'lb', x: mid.x + (dx / len) * stag, y: mid.y + (dy / len) * stag - 5 }, clip(rotulo, 44))));
    });
  }
  $('#edges').replaceChildren(...nos);
}

/* ---------------- vista (zoom e arraste do fundo) ---------------- */
function applyView() {
  const v = S.view;
  $('#world').setAttribute('transform', `translate(${v.x} ${v.y}) scale(${v.z})`);
  $('#zl').textContent = Math.round(v.z * 100) + '%';
}
function zoomEm(fator, cx, cy) {
  const v = S.view, z = Math.min(2.5, Math.max(.25, v.z * fator));
  v.x = cx - (cx - v.x) * (z / v.z);
  v.y = cy - (cy - v.y) * (z / v.z);
  v.z = z;
  applyView();
}
function fit() {
  const cs = S.g ? S.g.celulas : [];
  const box = $('#svg').getBoundingClientRect();
  if (!cs.length || !box.width) { S.view = { x: 60, y: 40, z: 1 }; return applyView(); }
  const x0 = Math.min(...cs.map(c => c.layout.x)), y0 = Math.min(...cs.map(c => c.layout.y));
  const x1 = Math.max(...cs.map(c => c.layout.x + c.layout.largura)), y1 = Math.max(...cs.map(c => c.layout.y + c.layout.altura));
  const z = Math.min(1, (box.width - 80) / (x1 - x0), (box.height - 80) / (y1 - y0));
  S.view = { z, x: (box.width - (x1 - x0) * z) / 2 - x0 * z, y: (box.height - (y1 - y0) * z) / 2 - y0 * z };
  applyView();
}

/* ---------------- interação ---------------- */
function select(sel) {
  S.sel = sel;
  drawEdges(); drawCells(); renderPanel();
}
function cancelarConexao(msg) {
  S.conectar = false; S.origem = null;
  renderBar(); drawCells();
  if (msg) status(msg);
}
async function clicarCelula(id) {
  if (!S.conectar) return select({ k: 'c', id });
  if (!S.origem) {
    S.origem = id; drawCells();
    return status(`Origem: ${celula(id).titulo}. Clique na célula de destino (${TIPOS[$('#tipo').value].texto}).`);
  }
  if (S.origem === id) return cancelarConexao('Conexão cancelada.');
  const origem = S.origem, tipo = $('#tipo').value;
  cancelarConexao();
  const r = await act(() => api('POST', `/ambientes/${S.id}/conexoes`, { origem_id: origem, destino_id: id, tipo }), 'Conexão criada. Nada circula por ela até você liberar.');
  if (r) { await act(reload); select({ k: 'x', id: r.conexao.id }); }
}
async function salvarLayout(c) {
  const ok = await act(() => api('PUT', `/celulas/${c.id}/layout`, { x: Math.round(c.layout.x), y: Math.round(c.layout.y) }), 'Posição salva (só aparência: as relações não mudaram).');
  if (!ok) await act(reload);
}
function pontoMundo(e) {
  const r = $('#svg').getBoundingClientRect();
  return { x: (e.clientX - r.left - S.view.x) / S.view.z, y: (e.clientY - r.top - S.view.y) / S.view.z };
}
function wire() {
  const svg = $('#svg');
  svg.addEventListener('pointerdown', e => {
    if (e.button !== 0) return;
    const cel = e.target.closest('.cell'), ar = e.target.closest('.edge');
    drag = { sx: e.clientX, sy: e.clientY, moved: false };
    if (cel) { const c = celula(Number(cel.dataset.id)); Object.assign(drag, { kind: 'cell', id: c.id, ox: c.layout.x, oy: c.layout.y, el: cel, chat: !!e.target.closest('.chat-open') }); }
    else if (ar) Object.assign(drag, { kind: 'edge', id: Number(ar.dataset.id) });
    else Object.assign(drag, { kind: 'pan', vx: S.view.x, vy: S.view.y });
    if (svg.setPointerCapture) { try { svg.setPointerCapture(e.pointerId); } catch { /* ignora */ } }
  });
  svg.addEventListener('pointermove', e => {
    if (!drag) return;
    const dx = e.clientX - drag.sx, dy = e.clientY - drag.sy;
    if (!drag.moved && Math.hypot(dx, dy) > 3) drag.moved = true;
    if (!drag.moved) return;
    if (drag.kind === 'pan') { S.view.x = drag.vx + dx; S.view.y = drag.vy + dy; applyView(); }
    if (drag.kind === 'cell' && !S.conectar) {
      const c = celula(drag.id);
      c.layout.x = drag.ox + dx / S.view.z; c.layout.y = drag.oy + dy / S.view.z;
      drag.el.setAttribute('transform', `translate(${c.layout.x} ${c.layout.y})`);
      drawEdges();
    }
  });
  const fim = () => {
    const d = drag; drag = null;
    if (!d) return;
    if (d.kind === 'cell') {
      if (!d.moved) clicarCelula(d.id);
      else if (!S.conectar) salvarLayout(celula(d.id));
    }
    else if (d.kind === 'edge' && !d.moved) select({ k: 'x', id: d.id });
    else if (d.kind === 'pan' && !d.moved) { if (S.conectar && S.origem) cancelarConexao('Conexão cancelada.'); else select(null); }
  };
  svg.addEventListener('pointerup', fim);
  svg.addEventListener('pointercancel', () => { drag = null; });
  svg.addEventListener('wheel', e => {
    e.preventDefault();
    const r = svg.getBoundingClientRect();
    zoomEm(e.deltaY < 0 ? 1.1 : 1 / 1.1, e.clientX - r.left, e.clientY - r.top);
  }, { passive: false });
  document.addEventListener('keydown', e => { if (e.key === 'Escape' && S.conectar) cancelarConexao('Conexão cancelada.'); });

  const centro = () => { const r = svg.getBoundingClientRect(); return [r.width / 2, r.height / 2]; };
  $('#zi').onclick = () => zoomEm(1.2, ...centro());
  $('#zo').onclick = () => zoomEm(1 / 1.2, ...centro());
  $('#zl').onclick = () => { S.view.z = 1; applyView(); };
  $('#fit').onclick = fit;
  $('#amb').onchange = e => act(() => openAmb(Number(e.target.value)));
  $('#filtro').onchange = e => { S.filtro = e.target.value; drawEdges(); drawCells(); };
  $('#tipo').onchange = () => { if (S.conectar && S.origem) status(`Origem: ${celula(S.origem).titulo}. Clique no destino (${TIPOS[$('#tipo').value].texto}).`); };
  $('#conectar').onclick = () => {
    if (S.conectar) return cancelarConexao('Conexão cancelada.');
    S.conectar = true; S.origem = null; renderBar();
    status(`Clique na célula de origem (${TIPOS[$('#tipo').value].texto}). Esc cancela.`);
  };
  $('#ambNovo').onclick = async () => {
    const nome = await ask('Nome da nova Colmeia');
    if (!nome) return;
    const r = await act(() => api('POST', '/ambientes', { nome }), 'Colmeia criada.');
    if (r) await act(() => loadAmbs(r.ambiente.id));
  };
  $('#ambRen').onclick = async () => {
    const nome = await ask('Novo nome da Colmeia', S.g.ambiente.nome);
    if (nome && nome !== S.g.ambiente.nome) { await act(() => api('PUT', '/ambientes/' + S.id, { nome }), 'Colmeia renomeada.'); await act(reload); }
  };
  $('#ambDel').onclick = async () => {
    if (!confirm(`Excluir a Colmeia "${S.g.ambiente.nome}" com ${S.g.celulas.length} célula(s), redes, conexões, conversas e o registro de compartilhamentos?`)) return;
    if (await act(() => api('DELETE', '/ambientes/' + S.id), 'Colmeia excluída.') !== undefined) await act(() => loadAmbs());
  };
  $('#celNova').onclick = async () => {
    const titulo = await ask('Título da célula (ex.: Planejamento)');
    if (!titulo) return;
    const r = await act(() => api('POST', `/ambientes/${S.id}/celulas`, { titulo }), 'Célula criada.');
    if (r) { await act(reload); select({ k: 'c', id: r.celula.id }); }
  };
  $('#askCancel').onclick = () => $('#dlgAsk').close('cancel');
  $('#chatFechar').onclick = () => $('#dlgChat').close();
}

/* ---------------- painel lateral ---------------- */
function renderPanel() {
  const p = $('#info');
  const s = S.sel;
  const alvo = !S.g ? [h('p', {}, 'Carregando…')] : !s ? painelGeral() : s.k === 'c' ? painelCelula(celula(s.id)) : painelConexao(conexao(s.id));
  p.replaceChildren(...alvo.flat(Infinity).filter(Boolean));
}
function painelGeral() {
  const g = S.g, r = g.resumo;
  const caixa = h('div', {}, h('small', {}, 'Carregando…'));
  mostrarCompartilhamentos(caixa, `/ambientes/${S.id}/compartilhamentos?limite=20`);
  return [
    h('h3', {}, '🐝 ' + g.ambiente.nome),
    h('small', {}, `${r.celulas} célula(s) · ${r.redes} rede(s) · ${r.conexoes} conexão(ões)`),
    h('small', {}, 'Modo derivado das IAs: ' + MODOS[r.modo_derivado]),
    h('small', {}, 'Selecione uma célula ou uma linha. Arrastar uma célula só muda a posição na tela; as relações lógicas ficam como estão.'),
    h('h4', {}, 'Conexões'),
    h('div', { class: 'leg' }, Object.entries(TIPOS).flatMap(([t, v]) => [
      h('svg', { viewBox: '0 0 34 10' }, h('path', { d: 'M1 5H28', class: 't-' + t, style: 'fill:none;stroke-width:2.6' }), h('path', { d: 'M27 1L33 5L27 9z', fill: v.cor })),
      h('span', {}, h('b', {}, v.texto + ': '), v.desc),
    ])),
    h('small', {}, 'Nenhuma conexão compartilha contexto por padrão: você escolhe o que pode circular em cada uma.'),
    h('h4', {}, 'Redes'),
    h('ul', { class: 'lista' }, g.redes.map((r2, i) => h('li', {},
      h('span', { class: 'sw', style: 'background:' + redeCor(r2, i) }),
      h('span', { class: 't', title: r2.descricao }, `${r2.nome} (${r2.celulas.length})`),
      h('button', { title: 'Destacar esta rede', onclick: () => { S.filtro = String(r2.id); $('#filtro').value = S.filtro; drawEdges(); drawCells(); } }, 'ver'),
      h('button', { title: 'Renomear', onclick: async () => { const n = await ask('Novo nome da rede', r2.nome); if (n && n !== r2.nome) { await act(() => api('PUT', '/redes/' + r2.id, { nome: n })); await act(reload); } } }, '✎'),
      h('button', { class: 'bad', title: 'Excluir rede (as células continuam existindo)', onclick: async () => { if (confirm(`Excluir a rede "${r2.nome}"? As células e conexões continuam existindo.`)) { await act(() => api('DELETE', '/redes/' + r2.id), 'Rede excluída.'); await act(reload); } } }, '✕'))) ),
    h('div', { class: 'row' }, h('input', { id: 'novaRede', placeholder: 'nova rede (ex.: Auditoria)' }),
      h('button', { onclick: async () => { const nome = $('#novaRede').value.trim(); if (!nome) return; await act(() => api('POST', `/ambientes/${S.id}/redes`, { nome }), 'Rede criada.'); await act(reload); } }, '+')),
    h('small', {}, 'Uma célula pode estar em várias redes sem ser duplicada. Rede agrupa por propósito; não é pasta nem hierarquia.'),
    h('h4', {}, 'O que já circulou'),
    caixa,
  ];
}
async function mostrarCompartilhamentos(caixa, caminho, filtro) {
  try {
    let lista = (await api('GET', caminho)).compartilhamentos;
    if (filtro) lista = lista.filter(filtro);
    caixa.replaceChildren(...(lista.length ? lista.map(c => h('div', { class: 'share' },
      h('b', {}, `${c.de_titulo} → ${c.para_titulo}`), ` · ${c.tipo} · ${c.created_at}`,
      c.origem_ref ? h('div', {}, 'origem: ' + c.origem_ref) : null,
      h('q', {}, c.conteudo))) : [h('small', {}, 'Nada foi compartilhado ainda.')]));
  } catch (e) { caixa.replaceChildren(h('small', {}, e.message)); }
}

async function carregarChatCelula(c, box) {
  const seletor = h('select', { title: 'IA que responderá nesta conversa' });
  const executaveis = c.ias.filter(i => i.provider_id && S.providers.some(p => p.id === i.provider_id));
  seletor.append(h('option', { value: '' }, 'Selecione a IA responsável'));
  executaveis.forEach(i => seletor.append(h('option', { value: i.id }, i.rotulo + (i.papel ? ' · ' + i.papel : ''))));
  const chaveIa = 'colmeia:ia:' + c.id;
  let iaGuardada = '';
  try { iaGuardada = localStorage.getItem(chaveIa) || ''; } catch { /* armazenamento opcional */ }
  if (executaveis.some(i => String(i.id) === iaGuardada)) seletor.value = iaGuardada;
  else if (executaveis.length === 1) seletor.value = String(executaveis[0].id);
  seletor.onchange = () => { try { localStorage.setItem(chaveIa, seletor.value); } catch { /* armazenamento opcional */ } };
  const pedidosBox = h('div', { class: 'review-inbox' });
  const historico = h('div', { class: 'cell-chat-log' });
  const entrada = h('textarea', { rows: 4, placeholder: 'Converse com a IA desta célula… (Ctrl+Enter para enviar)' });
  const statusChat = h('small', { class: 'chat-state' }, 'Carregando conversa…');
  const acoes = h('div', { class: 'chat-actions' });
  const enviar = h('button', { class: 'pri' }, 'Enviar');
  const revisar = h('button', {}, 'Revisar última resposta');
  const continuar = h('button', {}, 'Continuar');
  const corrigir = h('button', {}, 'Corrigir resposta');
  const cancelarVinculoRevisao = h('button', {
    disabled: true,
    onclick: () => {
      pedidoRevisaoAtivo = null;
      cancelarVinculoRevisao.disabled = true;
      status('Vínculo com o pedido cancelado. A próxima resposta ficará apenas no chat desta célula.', 'ok');
    }
  }, 'Cancelar resposta de revisão');
  acoes.append(enviar, revisar, continuar, corrigir, cancelarVinculoRevisao);
  box.replaceChildren(
    h('h4', {}, 'Pedidos de revisão recebidos'),
    pedidosBox,
    h('label', {}, 'IA responsável', seletor),
    statusChat, historico, entrada, acoes
  );
  let pedidoRevisaoAtivo = null;
  carregarPedidosRevisao(c, pedidosBox, entrada, seletor, pedido => {
    pedidoRevisaoAtivo = pedido;
    cancelarVinculoRevisao.disabled = false;
  });
  let mensagens = [];
  const pintar = () => {
    historico.replaceChildren(...mensagens.map(m => h('article', { class: 'msg ' + m.papel },
      h('small', {}, (m.papel === 'ia' ? 'IA' : m.papel === 'usuario' ? 'Você' : 'Sistema') + ' · ' + (m.created_at || 'agora')),
      m.conteudo)));
    historico.scrollTop = historico.scrollHeight;
  };
  try {
    const r = await api('GET', `/celulas/${c.id}/mensagens?limite=200`);
    mensagens = r.mensagens || []; pintar();
    statusChat.textContent = executaveis.length ? 'Conversa da célula · respostas executadas pelo Orquestrador' : 'Associe uma IA com conexão válida para iniciar a execução.';
  } catch (e) { statusChat.textContent = e.message; }
  const enviarPrompt = async (prompt) => {
    const texto = (prompt || entrada.value).trim();
    if (!texto || enviar.disabled) return;
    const ia = c.ias.find(i => i.id === Number(seletor.value));
    if (!ia || !ia.provider_id) return status('Escolha uma IA executável associada à célula.', 'bad');
    enviar.disabled = revisar.disabled = continuar.disabled = corrigir.disabled = true;
    cancelarVinculoRevisao.disabled = true;
    statusChat.textContent = 'Enviando ao Orquestrador…';
    try {
      const saved = await api('POST', `/celulas/${c.id}/mensagens`, { papel: 'usuario', ia_id: null, conteudo: texto });
      mensagens.push(saved.mensagem); pintar(); entrada.value = '';
      const history = mensagens.filter(m => m.papel === 'usuario' || m.papel === 'ia').map(m => ({ role: m.papel === 'usuario' ? 'user' : 'assistant', content: m.conteudo }));
      const response = await fetch('/api/chat', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ messages: history, provider_id: ia.provider_id, tools: false, write: false, mode: 'guided' })
      });
      if (!response.ok) {
        const err = await response.json().catch(() => ({}));
        throw new Error(err.message || err.error || 'Falha ao iniciar a IA (HTTP ' + response.status + ').');
      }
      let resposta = '', buffer = '';
      const reader = response.body.getReader(), decoder = new TextDecoder();
      const processarFrame = frame => {
        const dados = frame.split(/\r?\n/)
          .filter(x => x.startsWith('data:'))
          .map(x => x.slice(5).trim());
        if (!dados.length) return;
        let ev;
        try { ev = JSON.parse(dados.join('\n')); }
        catch { throw new Error('A IA enviou um evento de streaming inválido.'); }
        if (ev.type === 'text') {
          resposta += ev.delta || '';
          statusChat.textContent = 'IA respondendo…';
        } else if (ev.type === 'reset') {
          resposta = '';
          statusChat.textContent = 'Conexão instável · aguardando nova tentativa da IA…';
        } else if (ev.type === 'error') {
          throw new Error(ev.message || 'A IA retornou um erro.');
        } else if (ev.type === 'tool') {
          statusChat.textContent = 'IA usando ferramenta: ' + ev.name;
        }
      };
      while (true) {
        const { value, done } = await reader.read();
        buffer += decoder.decode(value || new Uint8Array(), { stream: !done });
        const frames = buffer.split(/\r?\n\r?\n/);
        buffer = frames.pop() || '';
        for (const frame of frames) processarFrame(frame);
        if (done) break;
      }
      if (buffer.trim()) processarFrame(buffer);
      if (!resposta.trim()) throw new Error('A IA encerrou sem produzir uma resposta.');
      let result;
      if (pedidoRevisaoAtivo) {
        const enviada = await api('POST', `/compartilhamentos/${pedidoRevisaoAtivo.id}/responder-revisao`, {
          ia_id: ia.id,
          conteudo: resposta
        });
        result = { mensagem: enviada.mensagem };
        pedidoRevisaoAtivo = null;
        cancelarVinculoRevisao.disabled = true;
        statusChat.textContent = 'Revisão respondida e devolvida à célula solicitante · ' + ia.rotulo;
      } else {
        result = await api('POST', `/celulas/${c.id}/mensagens`, { papel: 'ia', ia_id: ia.id, conteudo: resposta });
        statusChat.textContent = 'Resposta concluída · ' + ia.rotulo;
      }
      mensagens.push(result.mensagem); pintar();
      await carregarPedidosRevisao(c, pedidosBox, entrada, seletor, pedido => {
        pedidoRevisaoAtivo = pedido;
        cancelarVinculoRevisao.disabled = false;
      });
      await act(reload);
    } catch (e) {
      statusChat.textContent = 'Erro: ' + e.message;
      status(e.message, 'bad');
      try {
        const errMsg = await api('POST', `/celulas/${c.id}/mensagens`, { papel: 'sistema', ia_id: null, conteudo: 'Falha na execução: ' + e.message });
        mensagens.push(errMsg.mensagem); pintar();
      } catch { /* mantém o erro visível no painel */ }
    } finally {
      enviar.disabled = revisar.disabled = continuar.disabled = corrigir.disabled = false;
      cancelarVinculoRevisao.disabled = !pedidoRevisaoAtivo;
    }
  };
  enviar.onclick = () => enviarPrompt();
  entrada.onkeydown = e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); enviarPrompt(); } };
  const ultimaIA = () => [...mensagens].reverse().find(m => m.papel === 'ia')?.conteudo || '';
  revisar.onclick = () => { const a = ultimaIA(); if (a) enviarPrompt('Revise criticamente sua última resposta. Identifique erros, lacunas e pontos que precisam de evidência. Apresente uma versão revisada.\n\nResposta anterior:\n' + a); };
  continuar.onclick = () => enviarPrompt('Continue o trabalho desta célula a partir do histórico e da última resposta, sem repetir o que já foi concluído.');
  corrigir.onclick = () => { const a = ultimaIA(); if (a) enviarPrompt('Verifique e corrija os problemas da resposta anterior. Explique brevemente as correções.\n\nResposta anterior:\n' + a); };
}

async function carregarPedidosRevisao(c, caixa, entrada, seletor, selecionarPedido) {
  try {
    const r = await api('GET', '/ambientes/' + S.id + '/compartilhamentos?celula_id=' + c.id + '&limite=200');
    const itens = r.compartilhamentos || [];
    const pedidos = itens.filter(item => String(item.origem_ref || '').startsWith('pedido_revisao'));
    const respostas = itens.filter(item => String(item.origem_ref || '').startsWith('resposta_revisao:'));
    const pedidosPorResposta = new Map();
    for (const pedido of pedidos) {
      const pai = String(pedido.origem_ref || '').match(/rodada_revisao:(\d+)/);
      if (!pai) continue;
      const lista = pedidosPorResposta.get(Number(pai[1])) || [];
      lista.push(pedido);
      pedidosPorResposta.set(Number(pai[1]), lista);
    }
    const respostaDoPedido = pedido => respostas.find(item =>
      String(item.origem_ref || '').startsWith('resposta_revisao:' + pedido.id + ':ia:')
    );
    const avaliacaoDoPedido = pedido => itens.find(item =>
      item.origem_ref === 'avaliacao_revisao:' + pedido.id + ':aceita'
    );
    const renderPedido = (pedido, nivel = 0, visitados = new Set()) => {
      if (visitados.has(pedido.id)) return null;
      const caminho = new Set(visitados);
      caminho.add(pedido.id);
      const resposta = respostaDoPedido(pedido);
      const avaliacao = avaliacaoDoPedido(pedido);
      const filhos = resposta ? (pedidosPorResposta.get(resposta.id) || []) : [];
      const statusPedido = avaliacao ? 'Aceita pela solicitante' : resposta ? 'Respondido · aguardando decisão' : 'Pendente';
      const partes = [h('article', { class: 'review-step review-request' },
        h('small', {}, 'ETAPA ' + (nivel + 1) + ' · ' + statusPedido + ' · ' + (pedido.created_at || 'data indisponível')),
        h('b', {}, 'Pedido de ' + pedido.de_titulo + ' para ' + pedido.para_titulo),
        h('pre', {}, pedido.conteudo),
        pedido.para_celula_id === c.id && !resposta ? h('button', {
          class: 'pri',
          onclick: () => {
            selecionarPedido(pedido);
            entrada.value = 'Analise este pedido de revisão. Responda considerando a instrução e o contexto compartilhado abaixo. Não presuma acesso a arquivos ou informações que não foram fornecidos.\n\n' + pedido.conteudo;
            seletor.value = '';
            entrada.focus();
            entrada.scrollIntoView({ behavior: 'smooth', block: 'center' });
            status('Pedido carregado no chat. Escolha explicitamente a IA revisora antes de enviar.', 'ok');
          }
        }, 'Abrir no chat da célula revisora') : null
      )];
      if (resposta) {
        const idIa = Number(String(resposta.origem_ref || '').match(/:ia:(\d+)$/)?.[1] || 0);
        const celulaIa = S.g.celulas.find(item => item.id === resposta.de_celula_id);
        const ia = celulaIa?.ias.find(item => item.id === idIa);
        const acoes = [];
        if (resposta.para_celula_id === c.id) {
          acoes.push(h('button', {
            class: 'pri',
            disabled: !!avaliacao || filhos.length > 0,
            onclick: async () => {
              const resultado = await act(
                () => api('POST', '/compartilhamentos/' + resposta.id + '/aceitar-revisao', { comentario: '' }),
                'Resposta aceita e registrada no histórico.'
              );
              if (resultado) await carregarPedidosRevisao(c, caixa, entrada, seletor, selecionarPedido);
            }
          }, avaliacao ? 'Revisão aceita' : filhos.length ? 'Nova rodada aberta' : 'Aceitar revisão'));
          acoes.push(h('button', {
            disabled: !!avaliacao || filhos.length > 0 || !resposta.conexao_id,
            title: !resposta.conexao_id ? 'A conexão original foi removida; não é possível abrir outra rodada.' : '',
            onclick: async () => {
              const duvida = await ask('O que precisa ser esclarecido nesta revisão?');
              if (!duvida) return;
              const resultado = await act(
                () => api('POST', '/conexoes/' + resposta.conexao_id + '/solicitar-revisao', {
                  de_celula_id: c.id,
                  instrucao: 'Esclareça a resposta anterior e responda à dúvida indicada pela célula solicitante.',
                  contexto: 'Resposta anterior da revisão:\n' + resposta.conteudo + '\n\nDúvida da solicitante:\n' + duvida,
                  origem_ref: 'rodada_revisao:' + resposta.id
                }),
                'Pedido de esclarecimento enviado como nova rodada de revisão.'
              );
              if (resultado) await carregarPedidosRevisao(c, caixa, entrada, seletor, selecionarPedido);
            }
          }, filhos.length ? 'Esclarecimento solicitado' : 'Pedir esclarecimento'));
        }
        partes.push(h('article', { class: 'review-step review-response' },
          h('small', {}, 'RESPOSTA · ' + (ia?.rotulo || (idIa ? 'IA #' + idIa : 'IA não identificada')) + ' · ' + (resposta.created_at || 'data indisponível')),
          h('b', {}, 'Análise de ' + resposta.de_titulo),
          h('pre', {}, resposta.conteudo),
          acoes.length ? h('div', { class: 'row' }, acoes) : null,
          avaliacao ? h('small', {}, 'Aceitação registrada: ' + (avaliacao.created_at || 'data indisponível')) : null
        ));
      }
      for (const filho of filhos.sort((a, b) => String(a.created_at || '').localeCompare(String(b.created_at || '')))) {
        const etapa = renderPedido(filho, nivel + 1, caminho);
        if (etapa) partes.push(etapa);
      }
      return h('div', { class: 'review-thread', style: 'margin-left:' + Math.min(nivel, 4) * 12 + 'px' }, partes);
    };
    const idsRespostaConhecidos = new Set(respostas.map(item => item.id));
    const raizes = pedidos.filter(pedido => {
      const pai = String(pedido.origem_ref || '').match(/rodada_revisao:(\d+)/);
      return !pai || !idsRespostaConhecidos.has(Number(pai[1]));
    }).sort((a, b) => String(a.created_at || '').localeCompare(String(b.created_at || '')));
    const linhas = raizes.map(pedido => renderPedido(pedido)).filter(Boolean);
    caixa.replaceChildren(
      h('h5', {}, 'Histórico de revisões'),
      h('small', {}, 'Cada esclarecimento aparece ligado à resposta que o originou. O histórico é compartilhado entre a célula solicitante e a revisora.'),
      h('div', { class: 'review-timeline' }, ...(linhas.length ? linhas : [h('small', {}, 'Nenhuma revisão registrada para esta célula.')]))
    );
  } catch (e) {
    caixa.replaceChildren(h('small', {}, 'Não foi possível carregar o histórico de revisões: ' + e.message));
  }
}

function painelCelula(c) {
  const campo = (rot, el) => h('label', {}, rot, el);
  const titulo = h('input', { value: c.titulo, maxlength: 120 });
  const indice = h('input', { value: c.indice || '', maxlength: 32, placeholder: 'ex.: 1.2 (opcional, único na Colmeia)' });
  const funcao = h('textarea', { rows: 3, placeholder: 'O que esta célula faz' }); funcao.value = c.funcao;
  const estado = h('select', {}, h('option', { value: 'ativa' }, 'ativa'), h('option', { value: 'arquivada' }, 'arquivada')); estado.value = c.estado;
  const conns = S.g.conexoes.filter(x => x.origem_id === c.id || x.destino_id === c.id);
  const provSel = h('select', {}, h('option', { value: '' }, 'Escolha uma conexão cadastrada'));
  S.providers.forEach(p => provSel.append(h('option', { value: p.id }, `${p.name} · ${p.model || p.provider}${p.access_tier === 'paid' ? ' · paga' : ''}`)));
  const papel = h('input', { placeholder: 'papel nesta célula (ex.: revisora)' });
  const historico = h('div', {}), chatBox = h('section', { class: 'cell-chat' });
  carregarChatCelula(c, chatBox);
  return [
    h('h3', {}, 'Célula'),
    campo('Título', titulo), campo('Índice §', indice), campo('Função (o que ela faz)', funcao), campo('Estado', estado),
    h('div', { class: 'row' },
      h('button', { class: 'pri', onclick: async () => {
        const corpo = { titulo: titulo.value, funcao: funcao.value, indice: indice.value.trim() === '' ? null : indice.value.trim(), estado: estado.value };
        if (await act(() => api('PUT', '/celulas/' + c.id, corpo), 'Célula salva.')) await act(reload);
      } }, 'Salvar'),
      h('button', { onclick: () => abrirConversa(c) }, '💬 Conversa'),
      h('button', { title: 'Histórico de mudanças da função', onclick: async () => {
        const r = await act(() => api('GET', `/celulas/${c.id}/funcoes`));
        if (r) historico.replaceChildren(h('ul', { class: 'lista' }, r.funcoes.map(f => h('li', {}, h('span', { class: 't', title: f.funcao }, f.funcao), h('small', {}, f.created_at)))));
      } }, '📜')),
    historico,
    h('h4', {}, 'IAs desta célula'),
    h('ul', { class: 'lista' }, c.ias.length ? c.ias.map(i => {
      const prov = S.providers.find(p => p.id === i.provider_id);
      return h('li', {}, h('span', { class: 't' }, '🤖 ' + i.rotulo + (i.papel ? ' — ' + i.papel : '') + (prov ? ' · ' + prov.model : ' · sem conexão')),
        h('button', { class: 'bad', title: 'Remover IA da célula', onclick: async () => { await act(() => api('DELETE', '/ias/' + i.id)); await act(reload); } }, '✕'));
    }) : [h('li', {}, h('span', { class: 't' }, 'Nenhuma IA associada'))]),
    provSel, papel,
    h('div', { class: 'row end' }, h('button', { onclick: async () => {
      const p = S.providers.find(x => x.id === Number(provSel.value));
      if (!p) return status('Cadastre e habilite uma conexão em Provedores antes.', 'bad');
      if (await act(() => api('POST', `/celulas/${c.id}/ias`, { provider_id: p.id, rotulo: p.name, papel: papel.value }), 'IA associada à célula.')) await act(reload);
    } }, '+ Associar IA')),
    h('small', {}, 'A IA é uma conexão real do catálogo de provedores. O custo e as credenciais seguem as regras do Orquestrador.'),
    h('h4', {}, 'Chat da célula'),
    chatBox,
    h('h4', {}, 'Redes'),
    ...(S.g.redes.length ? S.g.redes.map((r, i) => h('label', { class: 'chk' },
      h('input', { type: 'checkbox', checked: c.redes.includes(r.id) || null, onchange: async e => {
        await act(() => api(e.target.checked ? 'PUT' : 'DELETE', `/redes/${r.id}/celulas/${c.id}`));
        await act(reload);
      } }), h('span', { class: 'sw', style: 'background:' + redeCor(r, i) }), r.nome)) : [h('small', {}, 'Crie redes no painel geral (clique no fundo).')]),
    h('h4', {}, 'Conexões'),
    h('ul', { class: 'lista' }, conns.length ? conns.map(x => {
      const o = celula(x.origem_id), d = celula(x.destino_id);
      return h('li', { class: 'link', onclick: () => select({ k: 'x', id: x.id }) }, h('span', { class: 't' }, `${o.titulo} ${TIPOS[x.tipo].texto} ${d.titulo}`));
    }) : [h('li', {}, h('span', { class: 't' }, 'Sem conexões'))]),
    h('h4', {}, 'Aparência'),
    h('div', { class: 'row' }, h('input', { type: 'color', value: HEX.test(c.layout.cor) ? c.layout.cor : '#10213f', title: 'Cor da célula (só aparência)',
      onchange: async e => { await act(() => api('PUT', `/celulas/${c.id}/layout`, { cor: e.target.value })); await act(reload); } }),
      h('button', { onclick: async () => { await act(() => api('PUT', `/celulas/${c.id}/layout`, { cor: '' })); await act(reload); } }, 'cor padrão')),
    h('div', { class: 'row end' }, h('button', { class: 'bad', onclick: async () => {
      if (!confirm(`Excluir a célula "${c.titulo}" com conexões, IAs e conversa? (Se ela já compartilhou conteúdo, arquive em vez de excluir.)`)) return;
      if (await act(() => api('DELETE', '/celulas/' + c.id), 'Célula excluída.') !== undefined) { S.sel = null; await act(reload); }
    } }, 'Excluir célula')),
  ];
}

function painelConexao(x) {
  const o = celula(x.origem_id), d = celula(x.destino_id);
  const forn = celula(x.fornecedor_id), cons = celula(x.consumidor_id);
  const lib = h('select', {}, Object.entries(COMPART).map(([v, t]) => h('option', { value: v }, t))); lib.value = x.compartilha;
  const rot = h('input', { value: x.rotulo, maxlength: 120, placeholder: 'rótulo opcional' });
  const de = h('select', {}, (x.bilateral ? [o, d] : [forn]).map(c => h('option', { value: c.id }, c.titulo)));
  const conteudo = h('textarea', { rows: 4, placeholder: 'Conteúdo que vai circular (mensagem, resumo, resultado…)' });
  const ref = h('input', { placeholder: 'de onde veio (ex.: msg 12) — opcional' });
  const liberado = x.compartilha !== 'nada';
  const hist = h('div', {});
  mostrarCompartilhamentos(hist, `/ambientes/${S.id}/compartilhamentos?limite=200`, c => c.conexao_id === x.id);
  const pedidoInstrucao = h('textarea', { rows: 2, placeholder: 'O que a célula revisora deve verificar?' });
  const pedidoContexto = h('textarea', { rows: 5, placeholder: 'Cole aqui somente o contexto que deseja compartilhar com a célula revisora.' });
  const pedidoRef = h('input', { placeholder: 'Referência opcional (ex.: mensagem 12)' });
  return [
    h('h3', {}, 'Conexão'),
    h('p', {}, h('b', {}, o.titulo), ` ${TIPOS[x.tipo].texto} `, h('b', {}, d.titulo)),
    h('small', {}, TIPOS[x.tipo].desc),
    h('small', {}, x.bilateral ? 'Relação bilateral: qualquer lado pode enviar.' : `Quem fornece o conteúdo: ${forn.titulo} → ${cons.titulo}.`),
    h('label', {}, 'O que pode circular por esta conexão', lib),
    h('small', {}, 'Por padrão nada circula. Liberar um tipo permite registrar envios deste tipo; o histórico completo da célula nunca é compartilhado.'),
    h('label', {}, 'Rótulo', rot),
    h('div', { class: 'row' },
      h('button', { class: 'pri', onclick: async () => { if (await act(() => api('PUT', '/conexoes/' + x.id, { compartilha: lib.value, rotulo: rot.value }), 'Conexão salva.')) await act(reload); } }, 'Salvar'),
      h('button', { class: 'bad', onclick: async () => { if (!confirm('Excluir esta conexão? O histórico do que já circulou é mantido.')) return; if (await act(() => api('DELETE', '/conexoes/' + x.id), 'Conexão excluída.') !== undefined) { S.sel = null; await act(reload); } } }, 'Excluir')),
    h('h4', {}, 'Registrar compartilhamento'),
    liberado ? [
      h('small', {}, `Tipo liberado: ${COMPART[x.compartilha]}.`),
      h('label', {}, 'Enviado por', de), conteudo, ref,
      h('div', { class: 'row end' }, h('button', { class: 'pri', onclick: async () => {
        const r = await act(() => api('POST', `/conexoes/${x.id}/compartilhar`, { de_celula_id: Number(de.value), tipo: x.compartilha, conteudo: conteudo.value, origem_ref: ref.value }), 'Compartilhamento registrado.');
        if (r) { conteudo.value = ''; ref.value = ''; mostrarCompartilhamentos(hist, `/ambientes/${S.id}/compartilhamentos?limite=200`, c => c.conexao_id === x.id); }
      } }, 'Registrar')),
    ] : [h('small', {}, 'Libere um tipo de conteúdo acima para poder registrar envios.')],
    ...(x.tipo === 'revisa' ? [
      h('h4', {}, 'Solicitar revisão'),
      h('small', {}, `A célula ${d.titulo} solicita; ${o.titulo} recebe o pedido. O contexto só é enviado quando você clicar no botão.`),
      ...(x.compartilha === 'mensagem' ? [
        h('label', {}, 'Instrução para a revisora', pedidoInstrucao),
        h('label', {}, 'Contexto explícito', pedidoContexto),
        h('label', {}, 'Referência de origem (opcional)', pedidoRef),
        h('div', { class: 'row end' }, h('button', { class: 'pri', onclick: async () => {
          if (!pedidoInstrucao.value.trim() || !pedidoContexto.value.trim()) return status('Informe a instrução e o contexto que serão compartilhados.', 'bad');
          const r = await act(() => api('POST', `/conexoes/${x.id}/solicitar-revisao`, {
            de_celula_id: d.id,
            instrucao: pedidoInstrucao.value,
            contexto: pedidoContexto.value,
            origem_ref: pedidoRef.value
          }), 'Pedido de revisão registrado na célula revisora.');
          if (r) {
            pedidoInstrucao.value = '';
            pedidoContexto.value = '';
            pedidoRef.value = '';
            mostrarCompartilhamentos(hist, `/ambientes/${S.id}/compartilhamentos?limite=200`, c => c.conexao_id === x.id);
          }
        } }, 'Enviar pedido de revisão')),
      ] : [h('small', {}, "Para solicitar revisão, libere 'Mensagem' em “O que pode circular por esta conexão” e salve.")]),
    ] : []),
    h('h4', {}, 'Já circulou por aqui'), hist,
  ];
}

/* O chat completo agora vive no painel lateral da própria célula. */
async function abrirConversa(c) { select({ k: 'c', id: c.id }); }

wire();
loadAmbs().catch(e => status('Servidor indisponível: ' + e.message, 'bad'));
