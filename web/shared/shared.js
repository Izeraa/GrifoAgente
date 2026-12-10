// ==========================================================
// shared.js — Código compartilhado entre Grifo e Yoagent
// Conecta ao backend Rust, renderiza mensagens, gerencia
// histórico, configurações e streaming SSE.
// ==========================================================

// ----------------------------------------------------------
// Elementos DOM (IDs que existem em AMBAS as páginas)
// ----------------------------------------------------------
const $ = (id) => document.getElementById(id);

const el = {
    app: $("app"),
    messages: $("messages"),
    welcome: $("welcome"),
    chips: $("chips"),
    composer: $("composer"),
    prompt: $("prompt"),
    send: $("send"),
    commandList: $("command_list"),
    commandFilter: $("command_filter"),
    newChat: $("new_chat"),
    folderLabel: $("folder_label"),
    connDot: $("conn_dot"),
    connLabel: $("conn_label"),
    connDetail: $("conn_detail"),
    settings: $("settings"),
    llamafileInput: $("llamafile_url"),
    providerSel: $("provider"),
    apiKeyInput: $("api_key"),
    modelInput: $("model_name"),
    modelList: $("model_list"),
    modelPick: $("model_pick"),
    modelFilter: $("model_filter"),
    listModelsBtn: $("list_models"),
    keyWrap: $("key_wrap"),
    modelWrap: $("model_wrap"),
    urlLabel: $("url_label"),
    urlHint: $("url_hint"),
    folderInput: $("agent_folder"),
    status: $("status"),
    optTools: $("opt_tools"),
    optWrite: $("opt_write"),
    saveBtn: $("save_config"),
    testBtn: $("test_connection"),
    composerBox: $("composer_box"),
    modeHint: $("mode_hint"),
    chatMode: $("chat_mode"),
};

const STORAGE_KEY = "grifo-chat-v1";
const SESSION_KEY = "grifo-session-id-v1";
function getSessionId() {
    try {
        let id = localStorage.getItem(SESSION_KEY);
        if (!id) {
            id = (globalThis.crypto?.randomUUID?.() || ("sess-" + Date.now() + "-" + Math.random().toString(36).slice(2)));
            localStorage.setItem(SESSION_KEY, id);
        }
        return id;
    } catch (_) { return "sess-" + Date.now(); }
}
function rotateSessionId() {
    try {
        const id = globalThis.crypto?.randomUUID?.() || ("sess-" + Date.now() + "-" + Math.random().toString(36).slice(2));
        localStorage.setItem(SESSION_KEY, id);
    } catch (_) { /* armazenamento indisponível */ }
}
const MAX_FILE_CHARS = 12000;

let history = [];
let busy = false;
let configured = false;
let controller = null;

// ----------------------------------------------------------
// Utilidades de texto
// ----------------------------------------------------------

function escapeHtml(text) {
    return text
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;");
}

function inlineMd(text) {
    return text
        .split(/(`[^`\n]+`)/)
        .map((seg, i) => {
            if (i % 2 === 1) return `<code>${seg.slice(1, -1)}</code>`;
            return seg
                .replace(/\*\*([^*\n]+)\*\*/g, "<strong>$1</strong>")
                .replace(/(^|[^*\w])\*([^*\n]+)\*(?![*\w])/g, "$1<em>$2</em>");
        })
        .join("");
}

function renderText(part) {
    const lines = escapeHtml(part).split("\n");
    let html = "";
    let para = [];
    let list = null;

    const flushPara = () => {
        if (para.length) html += `<p>${para.map(inlineMd).join("<br>")}</p>`;
        para = [];
    };
    const flushList = () => {
        if (list) {
            html += `<${list.tag}>${list.items.map((i) => `<li>${inlineMd(i)}</li>`).join("")}</${list.tag}>`;
        }
        list = null;
    };

    for (const line of lines) {
        const ul = line.match(/^\s*[-*]\s+(.*)$/);
        const ol = line.match(/^\s*\d+[.)]\s+(.*)$/);
        const heading = line.match(/^#{1,6}\s+(.*)$/);

        if (ul || ol) {
            flushPara();
            const tag = ul ? "ul" : "ol";
            if (list && list.tag !== tag) flushList();
            if (!list) list = { tag, items: [] };
            list.items.push((ul || ol)[1]);
        } else if (heading) {
            flushPara(); flushList();
            html += `<p><strong>${inlineMd(heading[1])}</strong></p>`;
        } else if (line.trim() === "") {
            flushPara(); flushList();
        } else {
            flushList();
            para.push(line);
        }
    }
    flushPara(); flushList();
    return html;
}

function renderMarkdown(text) {
    return text
        .split(/```/)
        .map((part, index) => {
            if (index % 2 === 1) {
                const code = part.replace(/^[^\n]*\n/, "");
                return `<pre><code>${escapeHtml(code.replace(/\n$/, ""))}</code></pre>`;
            }
            return renderText(part);
        })
        .join("");
}

function scrollToEnd() {
    el.messages.scrollTop = el.messages.scrollHeight;
}

// ----------------------------------------------------------
// API helper
// ----------------------------------------------------------

async function api(path, options) {
    const response = await fetch(path, options);
    let data = {};
    try { data = await response.json(); } catch (_) { /* sem JSON */ }
    if (!response.ok || data.success === false) {
        throw new Error(data.message || data.error || `Erro HTTP ${response.status}`);
    }
    return data;
}

// ----------------------------------------------------------
// Mensagens na tela
// ----------------------------------------------------------

function hideWelcome() {
    if (el.welcome) el.welcome.style.display = "none";
}

function addMessage(role, content, { error = false } = {}) {
    hideWelcome();

    const row = document.createElement("div");
    row.className = `msg ${role}${error ? " error" : ""}`;

    if (role === "agent") {
        const avatar = document.createElement("img");
        avatar.src = document.body.dataset.avatar || "grifo-avatar.jpg"; // cada modo define data-avatar no <body>
        avatar.alt = "";
        avatar.className = "who";
        row.appendChild(avatar);
    }

    const bubble = document.createElement("div");
    bubble.className = "bubble";
    if (role === "user") bubble.textContent = content;
    else bubble.innerHTML = renderMarkdown(content);

    row.appendChild(bubble);
    el.messages.appendChild(row);
    scrollToEnd();

    return { row, bubble };
}

// ----------------------------------------------------------
// Histórico
// ----------------------------------------------------------

async function archiveHistorySnapshot(messages, session = getSessionId()) {
    if (!Array.isArray(messages) || messages.length === 0) return;
    try {
        await fetch("/api/memory/conversations", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ session_id: session, messages }),
        });
    } catch (_) { /* memória histórica indisponível; o histórico local continua funcionando */ }
}

async function saveHistory() {
    const recent = history.slice(-60);
    try { localStorage.setItem(STORAGE_KEY, JSON.stringify(recent)); } catch (_) { /* sem armazenamento */ }
    try {
        await fetch("/api/history", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ messages: recent }),
        });
    } catch (_) { /* servidor indisponível */ }
    await archiveHistorySnapshot(recent);
}

async function restoreHistory() {
    let saved = [];
    try {
        const result = await fetch("/api/history").then((r) => r.json());
        if (result.success && Array.isArray(result.messages)) saved = result.messages;
    } catch (_) { /* usa localStorage */ }

    if (saved.length === 0) {
        try {
            const local = JSON.parse(localStorage.getItem(STORAGE_KEY) || "[]");
            if (Array.isArray(local)) saved = local;
        } catch (_) { saved = []; }
    }

    history = saved.filter((m) => m && typeof m.content === "string" && (m.role === "user" || m.role === "assistant"));
    for (const item of history) {
        addMessage(item.role === "user" ? "user" : "agent", item.content);
    }
}

function resetChat() {
    const previous = history.slice(-60);
    archiveHistorySnapshot(previous).finally(() => {});
    history = [];
    rotateSessionId();
    saveHistory();
    el.messages.querySelectorAll(".msg").forEach((node) => node.remove());
    el.welcome.style.display = "";
    scrollToEnd();
}

// ----------------------------------------------------------
// Streaming SSE
// ----------------------------------------------------------

async function readEvents(response, onEvent) {
    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let buffer = "";

    while (true) {
        const { value, done } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });

        let cut;
        while ((cut = buffer.indexOf("\n\n")) !== -1) {
            const block = buffer.slice(0, cut);
            buffer = buffer.slice(cut + 2);
            const data = block
                .split("\n")
                .filter((line) => line.startsWith("data:"))
                .map((line) => line.slice(5).replace(/^ /, ""))
                .join("\n");
            if (!data) continue;
            try { onEvent(JSON.parse(data)); } catch (_) { /* evento inválido */ }
        }
    }
}

// ----------------------------------------------------------
// Conversa com o modelo (Rust -> Llamafile)
// ----------------------------------------------------------

const SEND_ICON = '<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>';
const STOP_ICON = '<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>';

function setBusy(value) {
    busy = value;
    const stoppable = value && controller !== null;
    el.send.disabled = value && !stoppable;
    el.send.classList.toggle("stop", stoppable);
    el.send.innerHTML = stoppable ? STOP_ICON : SEND_ICON;
    el.send.setAttribute("aria-label", stoppable ? "Parar" : "Enviar");
}

/**
 * Envia mensagem ao modelo.
 * @param {string} userText - Texto enviado ao modelo
 * @param {string} [shownText] - Texto exibido na tela (padrão: userText)
 * @param {object} [options] - Opções do agente
 * @param {boolean} [options.tools=false] - Ativa ferramentas de leitura
 * @param {boolean} [options.write=false] - Ativa ferramentas de escrita
 */
async function askModel(userText, shownText = userText, options = {}) {
    if (busy) return;

    const { tools = false, write = false, mode = (el.chatMode?.value || "guided") } = options;

    addMessage("user", shownText);
    history.push({ role: "user", content: userText });

    const { row, bubble } = addMessage("agent", "");
    const typingHtml = '<span class="typing"><i></i><i></i><i></i></span>';
    bubble.innerHTML = `<div class="steps"></div><div class="reply">${typingHtml}</div>`;
    const stepsEl = bubble.querySelector(".steps");
    const replyEl = bubble.querySelector(".reply");

    let reply = "";
    let failure = "";
    let stopped = false;
    const running = [];

    controller = new AbortController();
    setBusy(true);

    try {
        const response = await fetch("/api/chat", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
                messages: history.slice(-20),
                tools: tools,
                write: write,
                mode: mode,
            }),
            signal: controller.signal,
        });

        if (!response.ok) {
            let message = `Erro HTTP ${response.status}`;
            try { message = (await response.json()).message || message; } catch (_) { /* sem JSON */ }
            throw new Error(message);
        }

        await readEvents(response, (event) => {
            if (event.type === "text") {
                reply += event.delta;
                replyEl.innerHTML = renderMarkdown(reply);
            } else if (event.type === "tool") {
                const step = document.createElement("div");
                step.className = "step run";
                step.textContent = `${event.name} ${event.detail || ""}`.trim();
                stepsEl.appendChild(step);
                running.push(step);
            } else if (event.type === "tool_end") {
                const step = running.shift();
                if (step) step.className = `step ${event.error ? "err" : "ok"}`;
            } else if (event.type === "reset") {
                reply = "";
                replyEl.innerHTML = typingHtml;
            } else if (event.type === "error") {
                failure = event.message;
            }
            scrollToEnd();
        });
    } catch (error) {
        if (error.name === "AbortError") stopped = true;
        else failure = error.message;
    }

    controller = null;

    if (reply) {
        history.push({ role: "assistant", content: reply });
        saveHistory();
    } else if (stopped) {
        history.pop();
        replyEl.textContent = "Resposta interrompida.";
    } else {
        history.pop();
        let message = failure || "O modelo não respondeu.";
        if (/tool|jinja/i.test(message) && tools) {
            message += "\n\nSe o modelo não aceita ferramentas, desligue-as em Configurações.";
        }
        row.classList.add("error");
        replyEl.textContent = message;
        setConnection("bad", "Sem resposta", "Verifique o celular e o IP");
    }

    setBusy(false);
    el.prompt.focus();
}

function stopReply() {
    if (controller) controller.abort();
}

// ----------------------------------------------------------
// Leitura de arquivos
// ----------------------------------------------------------

function fileBlock(path, text) {
    const clipped = text.length > MAX_FILE_CHARS;
    const body = (clipped ? text.slice(0, MAX_FILE_CHARS) : text).replace(/```/g, "``\u200b`");
    return { body, clipped, block: `Arquivo: ${path}\n\n\`\`\`\n${body}\n\`\`\`` };
}

async function readFile(path) {
    const data = await api(`/api/fs/read?path=${encodeURIComponent(path)}`);
    return data;
}

// ----------------------------------------------------------
// Sistema de comandos (genérico — cada modo registra os seus)
// ----------------------------------------------------------

let COMMANDS = [];

function registerCommands(commands) {
    COMMANDS = commands;
}

async function runCommand(text) {
    const [name, ...rest] = text.trim().split(/\s+/);
    const arg = rest.join(" ");
    const command = COMMANDS.find((c) => c.name === name.toLowerCase());

    if (!command) {
        addMessage("user", text);
        addMessage("agent", `Comando desconhecido: ${name}. Digite /ajuda para ver a lista.`, { error: true });
        return;
    }

    if (command.local) { command.local(); return; }

    if (command.needsArg && !arg) {
        addMessage("agent", `Use assim: ${command.name} ${command.arg}`, { error: true });
        return;
    }

    if (busy) return;

    try {
        if (command.ask) {
            setBusy(true);
            const prompt = await command.ask(arg);
            setBusy(false);
            const defaults = window.getDefaultAskOptions ? window.getDefaultAskOptions() : {};
            await askModel(prompt, text, { ...defaults, ...(command.options || {}) });
            return;
        }

        addMessage("user", text);
        setBusy(true);
        const result = await command.run(arg);
        addMessage("agent", result);
    } catch (error) {
        addMessage("agent", error.message, { error: true });
    } finally {
        setBusy(false);
    }
}

function pickCommand(command) {
    if (el.app) el.app.classList.remove("menu-open");

    if (command.insert) {
        el.prompt.value = command.insert;
        autoGrow();
        el.prompt.focus();
        return;
    }

    if (command.needsArg) {
        el.prompt.value = `${command.name} `;
        autoGrow();
        el.prompt.focus();
        return;
    }
    runCommand(command.name);
}

function renderCommands(filter = "") {
    if (!el.commandList) return;
    const term = filter.trim().toLowerCase().replace(/^\//, "");
    el.commandList.innerHTML = "";

    const visible = COMMANDS.filter(
        (c) => c.name.includes(term) || c.desc.toLowerCase().includes(term)
    );

    if (visible.length === 0) {
        const empty = document.createElement("li");
        empty.className = "empty-cmds";
        empty.textContent = "Nenhum comando encontrado.";
        el.commandList.appendChild(empty);
        return;
    }

    let currentGroup = "";
    for (const command of visible) {
        if (command.group !== currentGroup) {
            currentGroup = command.group;
            const title = document.createElement("li");
            title.className = "cmd-group";
            title.textContent = currentGroup;
            el.commandList.appendChild(title);
        }

        const item = document.createElement("li");
        const button = document.createElement("button");
        button.type = "button";
        button.className = "cmd";
        button.innerHTML =
            `<code>${command.name} ${escapeHtml(command.arg)}</code>` +
            `<span>${escapeHtml(command.desc)}</span>`;
        button.addEventListener("click", () => pickCommand(command));
        item.appendChild(button);
        el.commandList.appendChild(item);
    }
}

function renderChips(suggestions) {
    if (!el.chips) return;
    el.chips.innerHTML = "";
    for (const item of suggestions) {
        const chip = document.createElement("button");
        chip.type = "button";
        chip.className = "chip";
        chip.textContent = item.label;
        chip.addEventListener("click", () => runCommand(item.text));
        el.chips.appendChild(chip);
    }
}

// ----------------------------------------------------------
// Envio do formulário
// ----------------------------------------------------------

function autoGrow() {
    if (!el.prompt) return;
    el.prompt.style.height = "auto";
    el.prompt.style.height = Math.min(el.prompt.scrollHeight, 180) + "px";
}

async function submitPrompt() {
    if (busy) { stopReply(); return; }
    const text = el.prompt.value.trim();
    if (!text) return;

    el.prompt.value = "";
    autoGrow();

    if (text.startsWith("/")) {
        await runCommand(text);
    } else {
        // Cada modo define como enviar (via window.getDefaultAskOptions)
        const opts = window.getDefaultAskOptions ? window.getDefaultAskOptions() : {};
        await askModel(text, text, opts);
    }
}

// ----------------------------------------------------------
// Conexão e configurações
// ----------------------------------------------------------

function setConnection(state, label, detail) {
    if (el.connDot) el.connDot.className = `dot ${state}`;
    if (el.connLabel) el.connLabel.textContent = label;
    if (el.connDetail) el.connDetail.textContent = detail;
}

function showStatus(message, ok = true) {
    if (!el.status) return;
    el.status.textContent = message;
    el.status.className = `status ${ok ? "ok" : "bad"}`;
}

function openSettings() {
    if (el.app) el.app.classList.remove("menu-open");
    if (el.status) {
        el.status.textContent = "";
        el.status.className = "status";
    }
    if (el.settings && !el.settings.open) el.settings.showModal();
}

// Fontes do modelo: todas falam o protocolo OpenAI (/v1/chat/completions)
const PROVIDERS = {
    llamafile: { name: "Llamafile", label: "Endereço do Llamafile no celular", url: "http://IP-DO-CELULAR:8080/v1", hint: "Precisa começar com http:// e terminar em /v1.", key: false, model: false, models: [] },
    ollama:    { name: "Ollama", label: "Endereço do Ollama", url: "http://localhost:11434/v1", fill: true, hint: "Normalmente http://localhost:11434/v1. Informe o nome do modelo (ex.: llama3.2).", key: false, model: true, models: ["llama3.2"] },
    openai:    { name: "ChatGPT (OpenAI)", label: "Endereço da API da OpenAI", url: "https://api.openai.com/v1", fill: true, hint: "A chave é criada em platform.openai.com/api-keys. A assinatura do ChatGPT não inclui a API.", key: true, model: true, models: ["gpt-5.4-mini", "gpt-5.4-nano", "gpt-5.4"] },
    anthropic: { name: "Claude (Anthropic)", label: "Endereço da API do Claude", url: "https://api.anthropic.com/v1", fill: true, hint: "Chave da API do Claude. O Claude Code é uma ferramenta de terminal, não um endereço: aqui se usa a API.", key: true, model: true, models: ["claude-haiku-5-5", "claude-sonnet-5-5", "claude-opus-5-5"] },
    deepseek:  { name: "DeepSeek", label: "Endereço da API do DeepSeek", url: "https://api.deepseek.com", fill: true, hint: "Crie a chave no site da DeepSeek. Use Testar conexão para ver os nomes de modelo atuais.", key: true, model: true, models: ["deepseek-flash", "deepseek-v4-pro"] },
    nvidia:    { keyPh: "nvapi-...", name: "NVIDIA NIM", label: "Endereço da NVIDIA NIM", url: "https://integrate.api.nvidia.com/v1", fill: true, hint: "Chave (nvapi-...) criada em build.nvidia.com. O modelo vai no formato empresa/modelo.", key: true, model: true, models: ["meta/llama-3.1-8b-instruct", "deepseek-ai/deepseek-r1"] },
    remote:    { name: "Outro modelo remoto", label: "Endereço da API (compatível com OpenAI)", url: "https://openrouter.ai/api/v1", hint: "Precisa usar https://. Ex.: OpenRouter, Groq, Together.", key: true, model: true, models: [] },
};
let keyAlreadySaved = false;
let modelChoices = [];

// Lista de seleção de modelos (sugestões da fonte ou lista real da conta)
function renderModelPick() {
    if (!el.modelPick) return;
    const q = (el.modelFilter ? el.modelFilter.value : "").trim().toLowerCase();
    const cur = el.modelInput ? el.modelInput.value.trim() : "";
    const shown = modelChoices.filter((m) => m.toLowerCase().includes(q));
    const head = modelChoices.length
        ? `Escolher da lista (${shown.length} de ${modelChoices.length})`
        : "Sem lista — use Listar modelos da conta";
    el.modelPick.innerHTML = `<option value="">${head}</option>` +
        shown.map((m) => `<option value="${escapeHtml(m)}"${m === cur ? " selected" : ""}>${escapeHtml(m)}</option>`).join("");
}

function setModelChoices(list) {
    modelChoices = [...new Set(list)];
    if (el.modelList) el.modelList.innerHTML = modelChoices.map((m) => `<option value="${escapeHtml(m)}"></option>`).join("");
    renderModelPick();
}

function syncProvider(userChanged) {
    if (!el.providerSel) return;
    const p = PROVIDERS[el.providerSel.value] || PROVIDERS.llamafile;
    if (el.urlLabel) el.urlLabel.textContent = p.label;
    if (el.urlHint) el.urlHint.textContent = p.hint;
    el.llamafileInput.placeholder = p.url;
    if (el.keyWrap) el.keyWrap.hidden = !p.key;
    if (el.modelWrap) el.modelWrap.hidden = !p.model;
    if (el.apiKeyInput) el.apiKeyInput.placeholder = keyAlreadySaved ? "•••••• (salva — deixe vazio para manter)" : (p.keyPh || "sk-...");
    if (userChanged === true) {
        // Trocou a fonte na lista: preenche o endereço padrão e sugere modelos
        const urls = Object.values(PROVIDERS).map((x) => x.url);
        const cur = el.llamafileInput.value.trim();
        if (p.fill && (!cur || urls.includes(cur))) el.llamafileInput.value = p.url;
        if (!p.fill && urls.includes(cur)) el.llamafileInput.value = "";
        if (el.modelInput) el.modelInput.value = p.models[0] || "";
        if (el.modelFilter) el.modelFilter.value = "";
        setModelChoices(p.models);
    }
}
if (el.providerSel) el.providerSel.addEventListener("change", () => syncProvider(true));
if (el.modelPick) el.modelPick.addEventListener("change", () => { if (el.modelPick.value) el.modelInput.value = el.modelPick.value; });
if (el.modelFilter) el.modelFilter.addEventListener("input", renderModelPick);
if (el.modelInput) el.modelInput.addEventListener("input", renderModelPick);
if (el.listModelsBtn) el.listModelsBtn.addEventListener("click", () => testConnection());

function getConfig() {
    return {
        provider: el.providerSel ? el.providerSel.value : "llamafile",
        base_url: el.llamafileInput.value.trim(),
        api_key: el.apiKeyInput ? el.apiKeyInput.value.trim() : "",
        model: el.modelInput ? el.modelInput.value.trim() : "",
    };
}

function applyConfig(config) {
    if (el.providerSel) el.providerSel.value = config.provider || "llamafile";
    el.llamafileInput.value = config.base_url || "";
    if (el.modelInput) el.modelInput.value = config.model || "";
    renderModelPick();
    if (el.apiKeyInput) el.apiKeyInput.value = "";
    keyAlreadySaved = !!config.api_key_set;
    syncProvider();
    // A pasta pertence ao módulo Sistema: só atualiza a tela se a resposta a trouxer.
    if (config.agent_folder !== undefined) {
        if (el.folderInput) el.folderInput.value = config.agent_folder || "";
        if (el.folderLabel) el.folderLabel.textContent = config.agent_folder
            ? `Pasta autorizada: ${config.agent_folder}`
            : "Pasta autorizada: não definida";
    }
    configured = true;
}

async function saveConfig() {
    try {
        const result = await api("/api/config", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify(getConfig()),
        });
        applyConfig(result.config);
        showStatus(result.message);
        return true;
    } catch (error) {
        showStatus(error.message, false);
        return false;
    }
}

async function testConnection({ quiet = false } = {}) {
    if (!quiet) {
        el.testBtn.disabled = true;
        showStatus("Testando conexão...");
    }
    setConnection("wait", "Conectando...", el.llamafileInput.value);

    try {
        if (!quiet && !(await saveConfig())) {
            setConnection("bad", "Configuração inválida", "Abrir configurações");
            return;
        }

        const result = await api("/api/test", { method: "POST" });
        const models = result.models && result.models.length
            ? result.models.join(", ")
            : "nenhum modelo identificado";

        if (result.models && result.models.length) setModelChoices(result.models);
        const pname = (PROVIDERS[el.providerSel ? el.providerSel.value : "llamafile"] || PROVIDERS.llamafile).name;
        setConnection("ok", `${pname} conectado`, models);
        if (!quiet) showStatus(`${result.message} Modelos: ${models}.`);
    } catch (error) {
        setConnection("bad", "Sem conexão", "Abrir configurações");
        if (!quiet) showStatus(error.message, false);
    } finally {
        el.testBtn.disabled = false;
    }
}

async function loadConfig() {
    try {
        const result = await fetch("/api/config").then((r) => r.json());
        // A pasta pertence ao módulo Sistema e pode existir sem uma IA configurada.
        if (result.system && el.folderInput) {
            el.folderInput.value = result.system.agent_folder || "";
            if (el.folderLabel) el.folderLabel.textContent = result.system.agent_folder
                ? `Pasta autorizada: ${result.system.agent_folder}`
                : "Pasta autorizada: não definida";
        }
        if (result.success && result.config) {
            applyConfig(result.config);
            testConnection({ quiet: true });
            return;
        }
    } catch (_) { /* servidor indisponível */ }

    setConnection("bad", "Sem configuração de IA", "Abrir configurações");
    openSettings();
}

// ----------------------------------------------------------
// Opções do agente (tools/write) — guardadas no navegador
// ----------------------------------------------------------

const OPTS_KEY = "grifo-opts-v1";
const opts = (() => {
    try {
        return { tools: true, write: false, ...JSON.parse(localStorage.getItem(OPTS_KEY) || "{}") };
    } catch (_) {
        return { tools: true, write: false };
    }
})();

function saveOpts() {
    try { localStorage.setItem(OPTS_KEY, JSON.stringify(opts)); } catch (_) { /* sem armazenamento */ }
}

// O modo é uma preferência de conversa, independente das permissões das ferramentas.
try {
    const savedMode = localStorage.getItem("grifo-chat-mode");
    if (el.chatMode) {
        if (["free", "guided", "dif", "lego"].includes(savedMode)) el.chatMode.value = savedMode;
        el.chatMode.addEventListener("change", () => {
            try { localStorage.setItem("grifo-chat-mode", el.chatMode.value); } catch (_) { /* armazenamento opcional */ }
        });
    }
} catch (_) { /* armazenamento opcional */ }

// ----------------------------------------------------------
// Inicialização comum (roda em ambas as páginas)
// ----------------------------------------------------------

function initShared() {
    // Configura checkboxes de opções
    if (el.optTools) el.optTools.checked = opts.tools;
    if (el.optWrite) {
        el.optWrite.checked = opts.write;
        el.optWrite.disabled = !opts.tools;
    }

    if (el.optTools) {
        el.optTools.addEventListener("change", () => {
            opts.tools = el.optTools.checked;
            if (!opts.tools) { opts.write = false; if (el.optWrite) el.optWrite.checked = false; }
            if (el.optWrite) el.optWrite.disabled = !opts.tools;
            saveOpts();
        });
    }
    if (el.optWrite) {
        el.optWrite.addEventListener("change", () => {
            opts.write = el.optWrite.checked;
            saveOpts();
        });
    }

    // Event listeners de configurações
    if ($("open_settings")) $("open_settings").addEventListener("click", openSettings);
    if ($("open_settings_top")) $("open_settings_top").addEventListener("click", openSettings);
    if ($("open_single_ai")) $("open_single_ai").addEventListener("click", openSettings);
    if ($("open_app_settings")) $("open_app_settings").addEventListener("click", () => { const dialog = $("app_settings"); if (dialog && !dialog.open) dialog.showModal(); });
    if ($("close_app_settings")) $("close_app_settings").addEventListener("click", () => $("app_settings")?.close());
    if ($("save_app_settings")) $("save_app_settings").addEventListener("click", async () => {
        const target = $("app_settings_status");
        const button = $("save_app_settings");
        if (button) button.disabled = true;
        if (target) {
            target.textContent = "Salvando pasta autorizada...";
            target.className = "status";
        }
        try {
            const result = await api("/api/config/folder", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ agent_folder: $("agent_folder")?.value.trim() || "" }),
            });
            if (el.folderInput) el.folderInput.value = result.config.agent_folder || "";
            if (el.folderLabel) el.folderLabel.textContent = result.config.agent_folder
                ? `Pasta autorizada: ${result.config.agent_folder}`
                : "Pasta autorizada: não definida";
            if (target) target.textContent = result.message || "Pasta autorizada salva.";
        } catch (error) {
            if (target) {
                target.textContent = error.message || "Não foi possível salvar a pasta.";
                target.className = "status bad";
            }
        } finally {
            if (button) button.disabled = false;
        }
    });
    if ($("close_settings")) $("close_settings").addEventListener("click", () => el.settings.close());
    if (el.saveBtn) el.saveBtn.addEventListener("click", saveConfig);
    if (el.testBtn) el.testBtn.addEventListener("click", () => testConnection());

    // Event listeners do composer
    if (el.composer) {
        el.composer.addEventListener("submit", (event) => {
            event.preventDefault();
            submitPrompt();
        });
    }

    if (el.prompt) {
        el.prompt.addEventListener("keydown", (event) => {
            if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
                event.preventDefault();
                if (!busy) submitPrompt();
            }
        });

        el.prompt.addEventListener("input", () => {
            autoGrow();
            const value = el.prompt.value;
            if (value.startsWith("/") && !value.includes(" ") && el.commandFilter) {
                el.commandFilter.value = value;
                renderCommands(value);
            }
        });
    }

    // Filtro de comandos
    if (el.commandFilter) {
        el.commandFilter.addEventListener("input", () => renderCommands(el.commandFilter.value));
    }

    // Nova conversa
    if (el.newChat) {
        el.newChat.addEventListener("click", () => {
            resetChat();
            if (el.app) el.app.classList.remove("menu-open");
        });
    }

    // Menu mobile
    if ($("open_menu")) $("open_menu").addEventListener("click", () => el.app.classList.add("menu-open"));
    if ($("scrim")) $("scrim").addEventListener("click", () => el.app.classList.remove("menu-open"));

    // Carrega config e histórico
    restoreHistory();
    loadConfig();
}

// Exporta funções globais para os scripts de cada modo usarem
window.shared = {
    $,
    el,
    api,
    addMessage,
    askModel,
    stopReply,
    readFile,
    fileBlock,
    renderMarkdown,
    escapeHtml,
    scrollToEnd,
    setBusy,
    setConnection,
    showStatus,
    openSettings,
    saveConfig,
    testConnection,
    loadConfig,
    resetChat,
    getHistory: () => history,
    registerCommands,
    renderCommands,
    renderChips,
    pickCommand,
    runCommand,
    autoGrow,
    opts,
    saveOpts,
    initShared,
};