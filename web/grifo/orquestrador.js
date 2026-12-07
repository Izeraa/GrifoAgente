// Configuração central e leve da orquestração do Grifo.
(() => {
    const $ = (id) => document.getElementById(id);
    let providers = [];
    let selection = { primary_id: null, alternative_ids: [] };
    const catalogs = new Map();

    function el(tag, attrs = {}, text = "") {
        const node = document.createElement(tag);
        for (const [key, value] of Object.entries(attrs)) {
            if (key === "class") node.className = value;
            else if (key === "type" || key === "id" || key === "value" || key === "title") node[key] = value;
            else node.setAttribute(key, value);
        }
        if (text) node.textContent = text;
        return node;
    }

    function status(message, error = false) {
        const target = $("orchestration_status");
        if (target) {
            target.textContent = message;
            target.style.color = error ? "var(--bad)" : "var(--muted)";
        }
    }

    function selectedLabel(item) {
        return `${item.name} — ${item.provider} / ${item.model || "modelo não informado"}`;
    }

    function renderCatalog() {
        const target = $("orchestration_catalog");
        if (!target) return;
        target.replaceChildren();
        if (!providers.length) {
            target.appendChild(el("p", {}, "Cadastre uma conexão para montar o catálogo."));
            return;
        }

        for (const provider of providers) {
            const card = el("article", { class: "orchestration-catalog-card" });
            const heading = el("strong", {}, selectedLabel(provider));
            const discover = el("button", { type: "button", class: "ghost" }, "Consultar modelos");
            discover.addEventListener("click", () => discoverModels(provider.id, discover));
            card.append(heading, discover);

            const models = catalogs.get(provider.id) || [];
            if (!models.length) {
                card.appendChild(el("p", {}, "Catálogo ainda não consultado. A consulta é manual e não inicia modelos."));
            } else {
                const list = el("ul", { class: "orchestration-model-list" });
                for (const model of models) {
                    const capabilities = model.capabilities || {};
                    const known = Object.entries(capabilities)
                        .filter(([, value]) => value !== null && value !== undefined)
                        .map(([key, value]) => `${key}: ${value}`);
                    const item = el("li");
                    item.appendChild(el("span", {}, model.display_name || model.model_id || model.id));
                    item.appendChild(el("small", {}, known.length
                        ? known.join(" · ")
                        : "Capacidades ainda não verificadas; custo: não confirmado."));
                    list.appendChild(item);
                }
                card.appendChild(list);
            }
            target.appendChild(card);
        }
    }

    async function loadCatalog(provider) {
        try {
            const data = await window.shared.api(`/api/providers/${provider.id}/models`);
            catalogs.set(provider.id, data.models || []);
        } catch (_) {
            catalogs.set(provider.id, []);
        }
    }

    async function discoverModels(id, button) {
        if (button) button.disabled = true;
        status("Consultando a lista de modelos publicada pelo provedor. Nenhum modelo será iniciado.");
        try {
            const result = await window.shared.api(`/api/providers/${id}/discover`, { method: "POST" });
            const data = await window.shared.api(`/api/providers/${id}/models`);
            catalogs.set(id, data.models || []);
            renderCatalog();
            status(`Catálogo atualizado: ${result.discovered || 0} modelo(s) encontrado(s). Capacidades e preços continuam desconhecidos até serem verificados.`);
        } catch (error) {
            status(error.message, true);
        } finally {
            if (button) button.disabled = false;
        }
    }

    function render() {
        const primary = $("orchestration_primary");
        const alternatives = $("orchestration_alternatives");
        if (!primary || !alternatives) return;
        primary.replaceChildren(el("option", { value: "" }, "Seleção automática / configuração antiga"));
        alternatives.replaceChildren();

        for (const item of providers) {
            const option = el("option", { value: String(item.id) }, selectedLabel(item));
            primary.appendChild(option);
            const label = el("label", { class: "orchestration-option" });
            const check = el("input", { type: "checkbox", value: String(item.id) });
            check.checked = selection.alternative_ids.includes(item.id);
            check.addEventListener("change", saveSelection);
            label.append(check, el("span", {}, selectedLabel(item)));
            alternatives.appendChild(label);
        }
        primary.value = selection.primary_id == null ? "" : String(selection.primary_id);
        if (!providers.length) {
            alternatives.appendChild(el("small", {}, "Cadastre uma conexão abaixo para começar. A IA principal é suficiente."));
        }
        renderCatalog();
    }

    async function load() {
        try {
            const [providerData, selectionData] = await Promise.all([
                window.shared.api("/api/providers"),
                window.shared.api("/api/orchestration")
            ]);
            providers = (providerData.providers || []).filter((item) => item.enabled);
            selection = selectionData.selection || { primary_id: null, alternative_ids: [] };
            await Promise.all(providers.map(loadCatalog));
            render();
        } catch (error) {
            status(error.message, true);
        }
    }

    async function saveSelection() {
        const primary = $("orchestration_primary");
        if (!primary) return;
        const checks = [...$("orchestration_alternatives").querySelectorAll('input[type="checkbox"]:checked')];
        const payload = {
            primary_id: primary.value ? Number(primary.value) : null,
            alternative_ids: checks.map((input) => Number(input.value))
        };
        try {
            const result = await window.shared.api("/api/orchestration", {
                method: "PUT",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify(payload)
            });
            selection = result.selection;
            render();
            status("Seleção global salva. A IA principal será usada em todo o Grifo.");
        } catch (error) {
            status(error.message, true);
            await load();
        }
    }

    async function registerCurrent() {
        const form = window.shared;
        if (!form) return;
        const provider = $("provider").value;
        const base_url = $("llamafile_url").value.trim();
        const model = $("model_name").value.trim() || (provider === "llamafile" ? "local" : "");
        const api_key = $("api_key").value.trim();
        const access_tier = $("orchestration_access").value;
        const name = $("orchestration_name").value.trim() || $("provider").selectedOptions[0].textContent.trim();
        const local = provider === "llamafile" || provider === "ollama";

        if (!name || !base_url || !model) {
            status("Informe nome, endereço e modelo antes de cadastrar a conexão.", true);
            return;
        }
        if (!local && !api_key) {
            status("Informe a API Key para cadastrar este provedor. Ela será guardada no cofre local.", true);
            return;
        }

        // Cadastrar uma alternativa não deve sobrescrever grifo-config.json nem
        // trocar o modelo atualmente usado pelo chat.
        try {
            await form.api("/api/providers", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({
                    name, provider, kind: local ? "local" : "direct",
                    base_url, model, access_tier, enabled: true, priority: 0, api_key
                })
            });
            $("orchestration_name").value = "";
            status("Conexão cadastrada sem alterar a configuração geral do chat. Escolha a IA principal quando quiser.");
            await load();
        } catch (error) {
            status(error.message, true);
        }
    }

    function mount() {
        const dialog = $("settings");
        if (!dialog || !$("provider") || $("orchestration_panel")) return;

        const panel = el("section", { id: "orchestration_panel", class: "orchestration-panel" });
        panel.appendChild(el("h3", {}, "🎼 Orquestrador — líder da orquestra"));
        panel.appendChild(el("p", {}, "Uma IA principal basta para o Grifo funcionar. As demais ficam cadastradas como possibilidades e não são iniciadas nem consomem recursos enquanto não forem convocadas."));
        panel.appendChild(el("label", { for: "orchestration_primary" }, "IA principal — padrão para todo o Grifo"));
        panel.appendChild(el("select", { id: "orchestration_primary" }));
        panel.appendChild(el("label", {}, "IAs alternativas — adicionar com +"));
        const alternatives = el("div", { id: "orchestration_alternatives", class: "orchestration-alternatives" });
        panel.appendChild(alternatives);

        panel.appendChild(el("h4", {}, "Catálogo de modelos"));
        panel.appendChild(el("p", {}, "A descoberta consulta somente o endpoint /models do provedor. Não inicia modelos locais, não envia prompts e não testa capacidades por inferência."));
        panel.appendChild(el("div", { id: "orchestration_catalog", class: "orchestration-catalog" }));

        const add = el("div", { class: "orchestration-add" });
        add.appendChild(el("input", { id: "orchestration_name", type: "text", placeholder: "Nome para identificar esta IA" }));
        const tier = el("select", { id: "orchestration_access" });
        tier.append(el("option", { value: "unknown" }, "Custo não confirmado"), el("option", { value: "free" }, "Gratuita"), el("option", { value: "paid" }, "Paga"));
        add.appendChild(tier);
        const button = el("button", { type: "button", class: "ghost" }, "+ Adicionar IA configurada acima");
        button.addEventListener("click", registerCurrent);
        add.appendChild(button);
        panel.appendChild(add);
        panel.appendChild(el("small", {}, "O custo precisa ser classificado. Serviços pagos só entram porque o usuário os escolheu explicitamente. Endpoints locais continuam sujeitos à validação de segurança."));
        panel.appendChild(el("p", { id: "orchestration_status", class: "orchestration-status", role: "status" }));
        const save = el("button", { type: "button", class: "primary" }, "Salvar seleção de IAs");
        save.addEventListener("click", saveSelection);
        panel.appendChild(save);

        const firstLabel = dialog.querySelector('label[for="provider"]');
        if (firstLabel) dialog.querySelector(".settings-inner").insertBefore(panel, firstLabel);
        $("orchestration_primary")?.addEventListener("change", saveSelection);
        $("open_orchestration")?.addEventListener("click", () => {
            window.shared.openSettings();
            $("orchestration_panel")?.scrollIntoView({ behavior: "smooth", block: "start" });
        });
        load();
    }

    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mount);
    else mount();
})();
