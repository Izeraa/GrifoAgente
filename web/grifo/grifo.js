// ==========================================================
// grifo.js — Comandos específicos do Modo Grifo
// Foco: conversa pura, planejamento, análise de projeto,
// árvore genealógica. Ferramentas DESLIGADAS por padrão.
// ==========================================================

// Define que o Modo Grifo envia mensagens SEM ferramentas
window.getDefaultAskOptions = () => {
    const mode = document.getElementById("chat_mode")?.value || "guided";
    // Free, DIF e LEGO são modos com ferramentas (opt-in nas configurações).
    const free = mode === "free" || mode === "dif" || mode === "lego";
    return {
        // No Modo Grifo, ferramentas continuam opt-in nas configurações.
        tools: free && window.shared.opts.tools,
        write: free && window.shared.opts.write,
        mode,
    };
};

// ----------------------------------------------------------
// Comandos do Modo Grifo
// ----------------------------------------------------------

// ----------------------------------------------------------
// SendSqlite(file_name): monta o prompt de contexto de uma árvore
// (.sqlite do subprojeto) para a IA: arquivos locais, funções já
// implementadas e % concluído, + o objetivo. Inclui os subprojetos
// vinculados. Devolve o texto pronto para enviar ao agente.
// ----------------------------------------------------------
async function SendSqlite(file_name, goal = "", withSub = true) {
    const name = (file_name || "principal").trim();
    const query = new URLSearchParams({ goal: goal || "", sub: withSub ? "1" : "0" });
    const data = await window.shared.api(`/api/trees/${encodeURIComponent(name)}/prompt?${query}`);
    return data.prompt;
}
window.SendSqlite = SendSqlite;

const GRIFO_COMMANDS = [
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
        name: "/enviar-arvore",
        group: "Árvore Genealógica",
        arg: "[subprojeto] | <objetivo>",
        desc: "Envia a árvore (.sqlite) ao agente com o contexto do que existe e do que falta",
        ask: async (arg) => {
            // "Creator | adicionar FBX"  ->  árvore "Creator"; sem "|" usa a árvore "principal"
            const cut = arg.indexOf("|");
            const name = cut < 0 ? "principal" : arg.slice(0, cut).trim() || "principal";
            const goal = (cut < 0 ? arg : arg.slice(cut + 1)).trim();
            return await SendSqlite(name, goal);
        },
    },
    {
        name: "/planejar",
        group: "Planejamento",
        arg: "<descrição>",
        needsArg: true,
        desc: "O Grifo analisa e gera um plano de ação",
        ask: async (arg) => {
            // Contexto: a estrutura declarada no SQLite (§ código : arquivo [funções])
            let context = "";
            try {
                const m = await window.shared.api("/api/trees/principal/manifest");
                if (m.count > 0) context = `Estrutura atual do projeto:\n\`\`\`\n${m.manifest}\`\`\`\n\n`;
            } catch (_) { /* sem árvore ainda */ }
            return `${context}Analise o seguinte pedido e gere um plano de ação detalhado, listando os arquivos envolvidos (com o código §) e as funções necessárias:\n\n${arg}`;
        },
    },
    {
        name: "/arvore",
        group: "Árvore Genealógica",
        arg: "",
        desc: "Gera a árvore de arquivos da pasta autorizada",
        run: async () => {
            const data = await window.shared.api("/api/tree/scan", { method: "POST" });
            return `**Árvore gerada!**\n\n- ${data.nodes} arquivos/pastas\n- ${data.arrows} relacionamentos\n\nUse /ver-arvore para visualizar.`;
        },
    },
    {
        name: "/ver-arvore",
        group: "Árvore Genealógica",
        arg: "",
        desc: "Mostra a árvore visual com emojis",
        run: async () => {
            const data = await window.shared.api("/api/tree/view");
            const tree = data.tree;

            let output = "**Árvore do Projeto:**\n\n```\n";

            const nodes = tree.nodes;
            const arrows = tree.arrows;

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
    {
        name: "/manifesto",
        group: "Árvore Genealógica",
        arg: "[subprojeto]",
        desc: "Mostra a declaração § código : arquivo [funções] do subprojeto",
        run: async (arg) => {
            const name = (arg || "principal").trim();
            const data = await window.shared.api(`/api/trees/${encodeURIComponent(name)}/manifest`);
            return data.count ? `**Manifesto de ${name}:**\n\n\`\`\`\n${data.manifest}\`\`\`` : `O subprojeto "${name}" ainda não tem itens.`;
        },
    },
    {
        name: "/editar-arvore",
        group: "Árvore Genealógica",
        arg: "",
        desc: "Abre o editor visual da árvore (um .sqlite por subprojeto)",
        local: () => { window.location.href = "arvore.html"; },
    },
    {
        name: "/colmeia",
        group: "Colmeia",
        arg: "",
        desc: "Abre o Modo Colmeia (células, redes e conexões entre IAs)",
        local: () => { window.location.href = "colmeia.html"; },
    },
    {
        name: "/ver-funcoes",
        group: "Árvore Genealógica",
        arg: "<arquivo>",
        needsArg: true,
        desc: "Lista as funções registradas de um arquivo",
        run: async (arg) => {
            const data = await window.shared.api(`/api/tree/functions?path=${encodeURIComponent(arg)}`);
            if (!data.functions || data.functions.length === 0) {
                return `Nenhuma função registrada para \`${arg}\`. Use /arvore primeiro para popular o banco.`;
            }
            const lines = data.functions.map(f => `- **${f.name}**${f.signature ? ` \`${f.signature}\`` : ""} [${f.status}]`);
            return `**Funções em ${arg}:**\n\n${lines.join("\n")}`;
        },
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
        desc: "Lista todos os comandos do Modo Grifo",
        run: async () => {
            return GRIFO_COMMANDS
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
window.shared.registerCommands(GRIFO_COMMANDS);

// Renderiza chips de sugestão (focados em planejamento)
window.shared.renderChips([
    { label: "Planejar algo", text: "/planejar " },
    { label: "Ver árvore", text: "/ver-arvore" },
    { label: "Ajuda", text: "/ajuda" },
]);

// Inicializa o shared (event listeners, config, histórico)
window.shared.initShared();

// Veio do editor da árvore (botão "Enviar à IA"): deixa o prompt pronto na caixa de mensagem
try {
    const pending = sessionStorage.getItem("grifo:prefill");
    if (pending) {
        sessionStorage.removeItem("grifo:prefill");
        const box = document.getElementById("prompt");
        box.value = pending;
        box.dispatchEvent(new Event("input"));
        box.focus();
    }
} catch (_) { /* sem sessionStorage */ }