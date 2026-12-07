// Configuração central e leve da orquestração do Grifo.
(() => {
    const $ = (id) => document.getElementById(id);
    let providers = [];
    let selection = { primary_id: null, alternative_ids: [] };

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
    }

    async function load() {
        try {
            const [providerData, selectionData] = await Promise.all([
                window.shared.api("/api/providers"),
                window.shared.api("/api/orchestration")
            ]);
            providers = (providerData.providers || []).filter((item) => item.enabled);
            selection = selectionData.selection || { primary_id: null, alternative_ids: [] };
            render();
        } catch (error) {
            status(error.message, true);
        }
    }

    async function saveSelection() {
        const primary = $("orchestration_primary");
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
        if (!(await form.saveConfig())) return;
        const access_tier = $("orchestration_access").value;
        const name = $("orchestration_name").value.trim() || $("provider").selectedOptions[0].textContent;
        if (provider !== "llamafile" && provider !== "ollama" && !api_key) {
            status("Para cadastrar esta conexão, informe novamente a API Key no campo acima. Ela será guardada no cofre local.", true);
            return;
        }
        const kind = provider === "llamafile" || provider === "ollama" ? "local" : "direct";
        try {
            await form.api("/api/providers", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({
                    name, provider, kind, base_url, model, access_tier,
                    enabled: true, priority: 0, api_key
                })
            });
            status("IA cadastrada. Agora escolha se ela será a principal ou uma alternativa.");
            await load();
        } catch (error) {
            status(error.message, true);
        }
    }

    function mount() {
        const dialog = $("settings");
        const anchor = $("provider")?.parentElement;
        if (!dialog || !anchor || $("orchestration_panel")) return;

        const panel = el("section", { id: "orchestration_panel", class: "orchestration-panel" });
        panel.appendChild(el("h3", {}, "🎼 Orquestrador — líder da orquestra"));
        panel.appendChild(el("p", {}, "Uma IA principal basta para o Grifo funcionar. As demais ficam cadastradas como possibilidades e não são iniciadas nem consomem recursos enquanto não forem convocadas."));
        panel.appendChild(el("label", { for: "orchestration_primary" }, "IA principal — padrão para todo o Grifo"));
        panel.appendChild(el("select", { id: "orchestration_primary" }));
        panel.appendChild(el("label", {}, "IAs alternativas — adicionar com +"));
        const alternatives = el("div", { id: "orchestration_alternatives", class: "orchestration-alternatives" });
        panel.appendChild(alternatives);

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
