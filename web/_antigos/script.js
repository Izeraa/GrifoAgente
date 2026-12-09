// ==========================================================
// Grifo Agente - front end
// ==========================================================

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
    folderInput: $("agent_folder"),
    status: $("status"),
    optTools: $("opt_tools"),
    optWrite: $("opt_write"),
    saveBtn: $("save_config"),
    testBtn: $("test_connection"),
};

const STORAGE_KEY = "grifo-chat-v1";
const MAX_FILE_CHARS = 12000; // modelos no celular têm contexto curto

// Conversa enviada ao modelo: [{role: "user"|"assistant", content}]
let history = [];
let busy = false;
let configured = false;

// ----------------------------------------------------------
// Utilidades
// ----------------------------------------------------------

function escapeHtml(text) {
    return text
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;");
}

// Markdown mínimo e seguro: blocos de código, `código`, **negrito**, *itálico*,
// listas e títulos. Todo texto é escapado antes de virar HTML.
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
                const code = part.replace(/^[^\n]*\n/, ""); // remove a linguagem
                return `<pre><code>${escapeHtml(code.replace(/\n$/, ""))}</code></pre>`;
            }
            return renderText(part);
        })
        .join("");
}

function scrollToEnd() {
    el.messages.scrollTop = el.messages.scrollHeight;
}

const SEND_ICON = el.send.innerHTML;
const STOP_ICON = '<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>';
let controller = null; // AbortController da resposta em andamento

function setBusy(value) {
    busy = value;
    // Só dá para parar uma resposta do modelo (não um comando local)
    const stoppable = value && controller !== null;
    el.send.disabled = value && !stoppable;
    el.send.classList.toggle("stop", stoppable);
    el.send.innerHTML = stoppable ? STOP_ICON : SEND_ICON;
    el.send.setAttribute("aria-label", stoppable ? "Parar" : "Enviar");
}

async function api(path, options) {
    const response = await fetch(path, options);
    let data = {};
    try { data = await response.json(); } catch (_) { /* resposta sem JSON */ }
    if (!response.ok || data.success === false) {
        throw new Error(data.message || `Erro HTTP ${response.status}`);
    }
    return data;
}

// ----------------------------------------------------------
// Mensagens na tela
// ----------------------------------------------------------

function hideWelcome() {
    if (el.welcome) el.welcome.style.display = "none";
}

function addMessage(role, content, { save = true, error = false } = {}) {
    hideWelcome();

    const row = document.createElement("div");
    row.className = `msg ${role}${error ? " error" : ""}`;

    if (role === "agent") {
        const avatar = document.createElement("img");
        avatar.src = "grifo-avatar.jpg";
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

function addTyping() {
    const { row, bubble } = addMessage("agent", "");
    bubble.innerHTML = '<span class="typing"><i></i><i></i><i></i></span>';
    return row;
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
    } catch (_) { /* servidor indisponível: fica só no navegador */ }
}

async function restoreHistory() {
    let saved = [];
    try {
        const result = await fetch("/api/history").then((r) => r.json());
        if (result.success && Array.isArray(result.messages)) saved = result.messages;
    } catch (_) { /* usa o armazenamento do navegador */ }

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
    history = [];
    saveHistory();
    el.messages.querySelectorAll(".msg").forEach((node) => node.remove());
    el.welcome.style.display = "";
    scrollToEnd();
}

// ----------------------------------------------------------
// Conversa com o modelo (Rust -> Llamafile)
// ----------------------------------------------------------

// Opções do agente (guardadas no navegador)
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

// Lê a resposta em streaming (Server-Sent Events) e entrega cada evento JSON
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

async function askModel(userText, shownText = userText) {
    if (busy) return;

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
    const running = []; // passos de ferramenta ainda sem resultado

    controller = new AbortController();
    setBusy(true);

    try {
        const response = await fetch("/api/chat", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
                messages: history.slice(-20),
                tools: opts.tools,
                write: opts.write,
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
        history.pop(); // não guarda a pergunta que falhou
        let message = failure || "O modelo não respondeu.";
        if (/tool|jinja/i.test(message) && opts.tools) {
            message += "\n\nSe o Llamafile não aceita ferramentas, desligue-as em Configurações.";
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
// Comandos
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

const COMMANDS = [
    {
        name: "/listar", group: "Pasta", arg: "[subpasta]",
        desc: "Lista os arquivos da pasta autorizada",
        run: async (arg) => {
            const data = await api(`/api/fs/list?path=${encodeURIComponent(arg || "")}`);
            if (data.entries.length === 0) return "A pasta está vazia.";
            const lines = data.entries.map((e) => (e.dir ? `${e.name}/` : e.name));
            return `**${data.path}**\n\n\`\`\`\n${lines.join("\n")}\n\`\`\``;
        },
    },
    {
        name: "/ler", group: "Pasta", arg: "<arquivo>", needsArg: true,
        desc: "Mostra o conteúdo de um arquivo de texto",
        run: async (arg) => {
            const data = await readFile(arg);
            const { block, clipped } = fileBlock(data.path, data.content);
            return clipped ? `${block}\n\nMostrando só o começo do arquivo.` : block;
        },
    },
    {
        name: "/resumir", group: "Modelo", arg: "<arquivo>", needsArg: true,
        desc: "Lê um arquivo e pede um resumo ao modelo",
        ask: async (arg) => {
            const data = await readFile(arg);
            const { block, clipped } = fileBlock(data.path, data.content);
            return `Resuma o arquivo abaixo em poucos tópicos.${clipped ? " (Só o começo do arquivo foi enviado.)" : ""}\n\n${block}`;
        },
    },
    {
        name: "/explicar", group: "Modelo", arg: "<arquivo>", needsArg: true,
        desc: "Lê um arquivo e pede que o modelo explique",
        ask: async (arg) => {
            const data = await readFile(arg);
            const { block, clipped } = fileBlock(data.path, data.content);
            return `Explique o que este arquivo faz, de forma simples.${clipped ? " (Só o começo do arquivo foi enviado.)" : ""}\n\n${block}`;
        },
    },
    {
        name: "list_files", group: "Ferramentas do Yoagent", arg: "", insert: "Liste os arquivos da pasta e me diga o que há nela.",
        desc: "O agente lista pastas e arquivos",
    },
    {
        name: "read_file", group: "Ferramentas do Yoagent", arg: "", insert: "Leia o arquivo  e me explique o que ele faz.",
        desc: "O agente lê um arquivo de texto",
    },
    {
        name: "search", group: "Ferramentas do Yoagent", arg: "", insert: "Procure nos arquivos da pasta por ",
        desc: "O agente busca um texto em vários arquivos",
    },
    {
        name: "write_file", group: "Ferramentas do Yoagent", arg: "", insert: "Crie o arquivo  com o seguinte conteúdo: ",
        desc: "Cria um arquivo (precisa ser ativado nas configurações)",
    },
    {
        name: "edit_file", group: "Ferramentas do Yoagent", arg: "", insert: "No arquivo , troque  por ",
        desc: "Edita um arquivo (precisa ser ativado nas configurações)",
    },
    {
        name: "/modelos", group: "Conexão", arg: "",
        desc: "Mostra os modelos que o Llamafile oferece",
        run: async () => {
            const data = await api("/api/test", { method: "POST" });
            return data.models.length
                ? `Modelos disponíveis:\n\n\`\`\`\n${data.models.join("\n")}\n\`\`\``
                : "O Llamafile respondeu, mas não informou nenhum modelo.";
        },
    },
    {
        name: "/config", group: "Conexão", arg: "",
        desc: "Abre as configurações",
        local: () => openSettings(),
    },
    {
        name: "/limpar", group: "Conversa", arg: "",
        desc: "Apaga a conversa atual",
        local: () => resetChat(),
    },
    {
        name: "/ajuda", group: "Conversa", arg: "",
        desc: "Lista todos os comandos",
        run: async () =>
            COMMANDS.filter((c) => c.name.startsWith("/")).map((c) => `**${c.name}** ${c.arg}\n${c.desc}`).join("\n\n"),
    },
];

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
            await askModel(prompt, text);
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
    el.app.classList.remove("menu-open");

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

function renderChips() {
    const suggestions = [
        { label: "Listar a pasta", text: "/listar" },
        { label: "Ver modelos", text: "/modelos" },
        { label: "Ver todos os comandos", text: "/ajuda" },
    ];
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
        await askModel(text);
    }
}

el.composer.addEventListener("submit", (event) => {
    event.preventDefault();
    submitPrompt();
});

el.prompt.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
        event.preventDefault();
        if (!busy) submitPrompt();
    }
});

el.prompt.addEventListener("input", () => {
    autoGrow();
    // Digitar "/" filtra a lista de comandos da lateral
    const value = el.prompt.value;
    if (value.startsWith("/") && !value.includes(" ")) {
        el.commandFilter.value = value;
        renderCommands(value);
    }
});

el.commandFilter.addEventListener("input", () => renderCommands(el.commandFilter.value));
el.newChat.addEventListener("click", () => { resetChat(); el.app.classList.remove("menu-open"); });

// ----------------------------------------------------------
// Menu no celular
// ----------------------------------------------------------

$("open_menu").addEventListener("click", () => el.app.classList.add("menu-open"));
$("scrim").addEventListener("click", () => el.app.classList.remove("menu-open"));

// ----------------------------------------------------------
// Conexão e configurações
// ----------------------------------------------------------

function setConnection(state, label, detail) {
    el.connDot.className = `dot ${state}`;
    el.connLabel.textContent = label;
    el.connDetail.textContent = detail;
}

function showStatus(message, ok = true) {
    el.status.textContent = message;
    el.status.className = `status ${ok ? "ok" : "bad"}`;
}

function openSettings() {
    el.app.classList.remove("menu-open");
    el.status.textContent = "";
    el.status.className = "status";
    if (!el.settings.open) el.settings.showModal();
}

function getConfig() {
    return {
        llamafile_url: el.llamafileInput.value.trim(),
        agent_folder: el.folderInput.value.trim(),
    };
}

function applyConfig(config) {
    el.llamafileInput.value = config.llamafile_url;
    el.folderInput.value = config.agent_folder;
    el.folderLabel.textContent = `Pasta autorizada: ${config.agent_folder}`;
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

        setConnection("ok", "Llamafile conectado", models);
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
        if (result.success && result.config) {
            applyConfig(result.config);
            testConnection({ quiet: true });
            return;
        }
    } catch (_) { /* servidor indisponível */ }

    setConnection("bad", "Sem configuração", "Abrir configurações");
    openSettings();
}

el.optTools.checked = opts.tools;
el.optWrite.checked = opts.write;
el.optWrite.disabled = !opts.tools;

el.optTools.addEventListener("change", () => {
    opts.tools = el.optTools.checked;
    if (!opts.tools) { opts.write = false; el.optWrite.checked = false; }
    el.optWrite.disabled = !opts.tools;
    saveOpts();
});
el.optWrite.addEventListener("change", () => {
    opts.write = el.optWrite.checked;
    saveOpts();
});

$("open_settings").addEventListener("click", openSettings);
$("open_settings_top").addEventListener("click", openSettings);
$("close_settings").addEventListener("click", () => el.settings.close());
el.saveBtn.addEventListener("click", saveConfig);
el.testBtn.addEventListener("click", () => testConnection());

// ----------------------------------------------------------
// Início
// ----------------------------------------------------------

renderCommands();
renderChips();
restoreHistory();
loadConfig();


// Adicionar no array COMMANDS
{
    name: "/arvore",
    group: "Árvore Genealógica",
    arg: "",
    desc: "Gera a árvore de arquivos da pasta autorizada",
    run: async () => {
        const data = await api("/api/tree/scan", { method: "POST" });
        return `**Árvore gerada!**\n\n- ${data.nodes} arquivos/pastas\n- ${data.arrows} relacionamentos\n\nUse /ver-arvore para visualizar.`;
    },
},
{
    name: "/ver-arvore",
    group: "Árvore Genealógica",
    arg: "",
    desc: "Mostra a árvore visual com emojis",
    run: async () => {
        const data = await api("/api/tree/view");
        const tree = data.tree;

        // Construir árvore visual em texto
        let output = "**Árvore do Projeto:**\n\n```\n";

        const nodes = tree.nodes;
        const arrows = tree.arrows;

        // Encontrar raiz (sem parent_id)
        const root = nodes.find(n => !n.parent_id);
        if (!root) return "Árvore vazia. Use /arvore primeiro.";

        function buildTree(nodeId, prefix = "", isLast = true) {
            const node = nodes.find(n => n.id === nodeId);
            if (!node) return "";

            const connector = isLast ? "└── " : "├── ";
            let result = `${prefix}${connector}${node.emoji} ${node.name}\n`;

            const children = arrows
            .filter(a => a.from_node_id === nodeId && a.arrow_type === "contains")
            .map(a => a.to_node_id);

            for (let i = 0; i < children.length; i++) {
                const isLastChild = i === children.length - 1;
                const newPrefix = prefix + (isLast ? "    " : "│   ");
                result += buildTree(children[i], newPrefix, isLastChild);
            }

            return result;
        }

        output += `📁 ${root.name}/\n`;
        const rootChildren = arrows
        .filter(a => a.from_node_id === root.id && a.arrow_type === "contains")
        .map(a => a.to_node_id);

        for (let i = 0; i < rootChildren.length; i++) {
            const isLast = i === rootChildren.length - 1;
            output += buildTree(rootChildren[i], "", isLast);
        }

        output += "```";
        return output;
    },
},
