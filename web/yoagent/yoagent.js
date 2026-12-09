// ==========================================================
// yoagent.js — Comandos específicos do Modo Yoagent
// Foco: execução técnica, leitura, edição e busca de arquivos.
// Ferramentas LIGADAS por padrão (respeitando opt_write).
// ==========================================================

// Define que o Modo Yoagent envia mensagens COM ferramentas
window.getDefaultAskOptions = () => ({
    tools: true,
    write: window.shared.opts.write, // respeita o que o usuário configurou
    mode: document.getElementById("chat_mode")?.value || "guided",
});

// ----------------------------------------------------------
// Comandos do Modo Yoagent
// ----------------------------------------------------------

// Arquivo exposto à IA pelo /editar, esperando o /aplicar
let editTarget = null;

function lineDiff(a, b) {
    const count = (arr) => arr.reduce((m, l) => m.set(l, (m.get(l) || 0) + 1), new Map());
    const A = a.split("\n"), B = b.split("\n"), ca = count(A), cb = count(B);
    let add = 0, del = 0;
    for (const [l, n] of cb) add += Math.max(0, n - (ca.get(l) || 0));
    for (const [l, n] of ca) del += Math.max(0, n - (cb.get(l) || 0));
    return { add, del };
}

const YOAGENT_COMMANDS = [
    {
        name: "/tarefa",
        group: "Tarefas do Grifo",
        arg: "<objetivo>",
        needsArg: true,
        desc: "Salva a tarefa no SQLite e entrega um pacote objetivo à IA",
        ask: async (arg) => {
            const mode = document.getElementById("chat_mode")?.value || "guided";
            const data = await window.shared.api("/api/work-tasks", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ goal: arg, mode }),
            });
            return data.packet;
        },
    },
    {
        name: "/tarefas",
        group: "Tarefas do Grifo",
        arg: "",
        desc: "Lista as tarefas de trabalho persistidas no SQLite",
        run: async () => {
            const data = await window.shared.api("/api/work-tasks");
            if (!data.tasks.length) return "Ainda não há tarefas salvas.";
            return data.tasks.map(task =>
                `#${task.id} · [${task.status}] · ${task.mode}\n${task.goal}`
            ).join("\n\n");
        },
    },
    {
        name: "/continuar",
        group: "Tarefas do Grifo",
        arg: "<id>",
        needsArg: true,
        desc: "Entrega à IA o contexto e as evidências de uma tarefa anterior para continuar o trabalho",
        ask: async (arg) => {
            const id = Number(arg.trim());
            if (!Number.isSafeInteger(id) || id <= 0) throw new Error("Use: /continuar <id>");
            const data = await window.shared.api("/api/work-tasks/" + id + "/context");
            return data.packet;
        },
    },
    {
        name: "/handoff",
        group: "Tarefas do Grifo",
        arg: "<id>",
        needsArg: true,
        desc: "Salva uma versão imutável do pacote de continuidade da tarefa",
        run: async (arg) => {
            const id = Number(arg.trim());
            if (!Number.isSafeInteger(id) || id <= 0) throw new Error("Use: /handoff <id>");
            const data = await window.shared.api("/api/work-tasks/" + id + "/handoffs", { method: "POST" });
            return "Handoff v" + data.version + " salvo para a tarefa #" + id + ".";
        },
    },
    {
        name: "/handoffs",
        group: "Tarefas do Grifo",
        arg: "<id>",
        needsArg: true,
        desc: "Lista as versões de continuidade salvas para uma tarefa",
        run: async (arg) => {
            const id = Number(arg.trim());
            if (!Number.isSafeInteger(id) || id <= 0) throw new Error("Use: /handoffs <id>");
            const data = await window.shared.api("/api/work-tasks/" + id + "/handoffs");
            if (!data.handoffs.length) return "A tarefa #" + id + " ainda não possui handoffs salvos.";
            return data.handoffs.map(item => "Handoff v" + item.version + " · " + item.created_at).join("\n");
        },
    },
    {
        name: "/status-tarefa",
        group: "Tarefas do Grifo",
        arg: "<id> | <estado> | [observação]",
        needsArg: true,
        desc: "Atualiza o estado de uma tarefa e registra a transição no histórico",
        run: async (arg) => {
            const [rawId, rawStatus, ...noteParts] = arg.split("|");
            const id = Number(rawId.trim());
            const status = (rawStatus || "").trim();
            const note = noteParts.join("|").trim();
            if (!Number.isSafeInteger(id) || id <= 0 || !status) {
                throw new Error("Use: /status-tarefa <id> | <estado> | [observação]");
            }
            const data = await window.shared.api("/api/work-tasks/" + id + "/status", {
                method: "PUT",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ status, note }),
            });
            return "Tarefa #" + data.task.id + ": " + data.task.status + (note ? "\nObservação registrada: " + note : "");
        },
    },

    {
        name: "/editar",
        group: "Editar com IA",
        arg: "<arquivo> | <o que mudar>",
        needsArg: true,
        desc: "Expõe o arquivo para a IA analisar e propor a mudança (depois use /aplicar)",
        ask: async (arg) => {
            const cut = arg.indexOf("|");
            const file = (cut < 0 ? arg : arg.slice(0, cut)).trim();
            const instruction = cut < 0 ? "" : arg.slice(cut + 1).trim();
            if (!file || !instruction) throw new Error("Use: /editar <arquivo> | <o que mudar>");
            const data = await window.shared.readFile(file);
            const { block, clipped } = window.shared.fileBlock(data.path, data.content);
            if (clipped) throw new Error("Arquivo grande demais para editar inteiro de uma vez. Peça mudanças pontuais ao agente (edit_file).");
            editTarget = { path: file, original: data.content };
            return `Analise e modifique o arquivo abaixo.\n\nO que mudar: ${instruction}\n\n` +
                `Responda assim:\n1. Análise curta (2 a 4 linhas) do que precisa mudar.\n` +
                `2. O arquivo COMPLETO já modificado, dentro de UM único bloco de código, sem omitir trechos.\n` +
                `3. Lista curta das mudanças feitas.\n\n${block}`;
        },
    },
    {
        name: "/aplicar",
        group: "Editar com IA",
        arg: "",
        desc: "Grava no arquivo o código proposto pela IA na última resposta (cria .bak)",
        run: async () => {
            if (!editTarget) return "Nada para aplicar. Use /editar <arquivo> | <o que mudar> primeiro.";
            if (!window.shared.opts.write) return "A escrita está desligada. Ative \"Deixar o agente criar e editar arquivos\" em /config.";
            const last = [...window.shared.getHistory()].reverse().find((m) => m.role === "assistant");
            const blocks = last ? [...last.content.matchAll(/```[^\n]*\n([\s\S]*?)```/g)].map((m) => m[1]) : [];
            if (!blocks.length) return "A última resposta da IA não tem bloco de código para aplicar.";
            let novo = blocks.reduce((a, b) => (b.length > a.length ? b : a)).replace(/\n+$/, "");
            novo += editTarget.original.endsWith("\n") ? "\n" : "";
            const { add, del } = lineDiff(editTarget.original, novo);
            if (!confirm(`Gravar em ${editTarget.path}?\n+${add} linhas, −${del} linhas.\nUma cópia .bak será criada.`)) return "Cancelado. O arquivo não foi alterado.";
            const r = await window.shared.api("/api/fs/write", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ path: editTarget.path, content: novo, write: true }),
            });
            editTarget.original = novo;
            return `**Arquivo atualizado** (+${add} / −${del} linhas)\n\n- ${r.path}\n- Backup: ${r.backup}`;
        },
    },
    {
        name: "/listar",
        group: "Pasta",
        arg: "[subpasta]",
        desc: "Lista os arquivos da pasta autorizada",
        run: async (arg) => {
            const data = await window.shared.api(`/api/fs/list?path=${encodeURIComponent(arg || "")}`);
            if (data.entries.length === 0) return "A pasta está vazia.";
            const lines = data.entries.map((e) => (e.dir ? `${e.name}/` : e.name));
            return `**${data.path}**\n\n\`\`\`\n${lines.join("\n")}\n\`\`\``;
        },
    },
    {
        name: "/ler",
        group: "Pasta",
        arg: "<arquivo>",
        needsArg: true,
        desc: "Mostra o conteúdo de um arquivo de texto",
        run: async (arg) => {
            const data = await window.shared.readFile(arg);
            const { block, clipped } = window.shared.fileBlock(data.path, data.content);
            return clipped ? `${block}\n\nMostrando só o começo do arquivo.` : block;
        },
    },
    {
        name: "/resumir",
        group: "Modelo",
        arg: "<arquivo>",
        needsArg: true,
        desc: "Lê um arquivo e pede um resumo ao modelo",
        ask: async (arg) => {
            const data = await window.shared.readFile(arg);
            const { block, clipped } = window.shared.fileBlock(data.path, data.content);
            return `Resuma o arquivo abaixo em poucos tópicos.${clipped ? " (Só o começo do arquivo foi enviado.)" : ""}\n\n${block}`;
        },
    },
    {
        name: "/explicar",
        group: "Modelo",
        arg: "<arquivo>",
        needsArg: true,
        desc: "Lê um arquivo e pede que o modelo explique",
        ask: async (arg) => {
            const data = await window.shared.readFile(arg);
            const { block, clipped } = window.shared.fileBlock(data.path, data.content);
            return `Explique o que este arquivo faz, de forma simples.${clipped ? " (Só o começo do arquivo foi enviado.)" : ""}\n\n${block}`;
        },
    },
    {
        name: "list_files",
        group: "Ferramentas do Yoagent",
        arg: "",
        insert: "Liste os arquivos da pasta e me diga o que há nela.",
        desc: "O agente lista pastas e arquivos",
    },
    {
        name: "read_file",
        group: "Ferramentas do Yoagent",
        arg: "",
        insert: "Leia o arquivo e me explique o que ele faz.",
        desc: "O agente lê um arquivo de texto",
    },
    {
        name: "search",
        group: "Ferramentas do Yoagent",
        arg: "",
        insert: "Procure nos arquivos da pasta por ",
        desc: "O agente busca um texto em vários arquivos",
    },
    {
        name: "write_file",
        group: "Ferramentas do Yoagent",
        arg: "",
        insert: "Crie o arquivo com o seguinte conteúdo: ",
        desc: "Cria um arquivo (precisa ser ativado nas configurações)",
    },
    {
        name: "edit_file",
        group: "Ferramentas do Yoagent",
        arg: "",
        insert: "No arquivo , troque por ",
        desc: "Edita um arquivo (precisa ser ativado nas configurações)",
    },
    {
        name: "/modelos",
        group: "Conexão",
        arg: "",
        desc: "Mostra os modelos que a fonte atual oferece",
        run: async () => {
            const data = await window.shared.api("/api/test", { method: "POST" });
            return data.models.length
                ? `Modelos disponíveis:\n\n\`\`\`\n${data.models.join("\n")}\n\`\`\``
                : "A fonte respondeu, mas não informou nenhum modelo.";
        },
    },
    {
        name: "/config",
        group: "Conexão",
        arg: "",
        desc: "Abre as configurações",
        local: () => window.shared.openSettings(),
    },
    {
        name: "/limpar",
        group: "Conversa",
        arg: "",
        desc: "Apaga a conversa atual",
        local: () => window.shared.resetChat(),
    },
    {
        name: "/ajuda",
        group: "Conversa",
        arg: "",
        desc: "Lista todos os comandos do Modo Yoagent",
        run: async () => {
            return YOAGENT_COMMANDS
                .filter((c) => c.name.startsWith("/"))
                .map((c) => `**${c.name}** ${c.arg}\n${c.desc}`)
                .join("\n\n");
        },
    },
];

// ----------------------------------------------------------
// Inicialização
// ----------------------------------------------------------

// Registra os comandos
window.shared.registerCommands(YOAGENT_COMMANDS);

// Renderiza chips de sugestão (focados em execução)
window.shared.renderChips([
    { label: "Listar a pasta", text: "/listar" },
    { label: "Ver modelos", text: "/modelos" },
    { label: "Ajuda", text: "/ajuda" },
]);

// Inicializa o shared (event listeners, config, histórico)
window.shared.initShared();