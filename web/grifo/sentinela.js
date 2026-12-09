(() => {
    const $ = (id) => document.getElementById(id);
    const button = $("sentinel_power_button");
    const powerStatus = $("sentinel_power_status");
    const dialog = $("sentinel_settings");
    if (!button || !powerStatus || !dialog) return;

    let enabled = false;
    let busy = false;
    const api = async (url, options = {}) => {
        const response = await fetch(url, options);
        let data = {};
        try { data = await response.json(); } catch (_) {}
        if (!response.ok || data.success === false) {
            throw new Error(data.message || `Falha HTTP ${response.status}`);
        }
        return data;
    };
    const node = (tag, className, text) => {
        const item = document.createElement(tag);
        if (className) item.className = className;
        if (text !== undefined) item.textContent = text;
        return item;
    };
    const showPower = (message, error = false) => {
        powerStatus.textContent = message;
        powerStatus.dataset.state = error ? "error" : enabled ? "on" : "off";
        button.textContent = enabled ? "🦅 Desligar Sentinela Grifo" : "🦅 Ligar Sentinela Grifo";
        button.setAttribute("aria-pressed", String(enabled));
        button.disabled = busy;
    };

    async function refreshRuntime() {
        try {
            const data = await api("/api/sentinel/runtime");
            enabled = Boolean(data.enabled);
            const runtime = data.runtime === "online" ? "llama.cpp online" : "llama.cpp offline";
            const model = data.model_file || "nenhum .gguf encontrado em /guf";
            showPower((enabled ? "Ativo" : "Desligado") + " · " + runtime + " · " + model);
        } catch (error) {
            showPower(error.message, true);
        }
    }

    async function loadSettings() {
        try {
            const data = await api("/api/sentinel/settings");
            $("sentinel_base_url").value = data.settings.base_url || "";
            $("sentinel_model").value = data.settings.model || "";
            $("sentinel_settings_status").textContent = "Configuração carregada do SQLite.";
        } catch (error) {
            $("sentinel_settings_status").textContent = error.message;
        }
    }

    async function saveSettings() {
        const status = $("sentinel_settings_status");
        const save = $("sentinel_save_settings");
        save.disabled = true;
        status.textContent = "Salvando...";
        try {
            const data = await api("/api/sentinel/settings", {
                method: "PUT",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({
                    enabled,
                    base_url: $("sentinel_base_url").value.trim(),
                    model: $("sentinel_model").value.trim()
                })
            });
            $("sentinel_base_url").value = data.settings.base_url;
            $("sentinel_model").value = data.settings.model;
            status.textContent = "Configuração salva no SQLite.";
        } catch (error) {
            status.textContent = error.message;
        } finally {
            save.disabled = false;
        }
    }

    async function loadEvents(id) {
        const target = $("sentinel_events");
        target.replaceChildren(node("p", "", "Carregando eventos..."));
        try {
            const data = await api(`/api/sentinel/missions/${id}/events`);
            target.replaceChildren();
            if (!data.events.length) {
                target.appendChild(node("p", "", "Esta missão ainda não registrou eventos."));
                return;
            }
            for (const event of data.events) {
                const card = node("article", "sentinel-card");
                card.append(
                    node("strong", "", `#${event.id} · ${event.tool} · ${event.status}`),
                    node("p", "", event.result || ""),
                    node("small", "", `${event.result_chars} caracteres · ${event.created_at}`)
                );
                const args = node("details", "sentinel-details");
                args.append(node("summary", "", "Argumentos registrados (dados sensíveis omitidos)"));
                const pre = node("pre", "", JSON.stringify(event.arguments, null, 2));
                args.appendChild(pre);
                card.appendChild(args);
                target.appendChild(card);
            }
        } catch (error) {
            target.replaceChildren(node("p", "sentinel-error", error.message));
        }
    }

    async function analyzeMission(id, actionButton) {
        actionButton.disabled = true;
        actionButton.textContent = "Analisando...";
        try {
            const data = await api(`/api/sentinel/missions/${id}/analyze`, { method: "POST" });
            $("sentinel_settings_status").textContent =
                `Análise concluída: ${data.accepted_count || 0} proposta(s) enviada(s) para revisão.`;
            await Promise.all([loadProposals(), loadEvents(id)]);
        } catch (error) {
            $("sentinel_settings_status").textContent = error.message;
        } finally {
            actionButton.disabled = false;
            actionButton.textContent = "Analisar missão";
        }
    }

    async function loadMissions() {
        const target = $("sentinel_missions");
        target.replaceChildren(node("p", "", "Carregando missões..."));
        try {
            const data = await api("/api/sentinel/missions");
            target.replaceChildren();
            if (!data.missions.length) {
                target.appendChild(node("p", "", "Nenhuma missão registrada ainda. O Sentinela registra sessões em que as ferramentas estão habilitadas."));
                return;
            }
            for (const mission of data.missions) {
                const card = node("article", "sentinel-card");
                card.append(
                    node("strong", "", `Missão #${mission.id} · ${mission.status}`),
                    node("p", "", mission.goal),
                    node("small", "", `${mission.event_count} evento(s) · iniciada em ${mission.started_at}`)
                );
                const actions = node("div", "sentinel-actions");
                const events = node("button", "ghost", "Ver eventos");
                events.type = "button";
                events.addEventListener("click", () => loadEvents(mission.id));
                actions.appendChild(events);
                if (mission.event_count > 0) {
                    const analyze = node("button", "ghost", "Analisar missão");
                    analyze.type = "button";
                    analyze.addEventListener("click", () => analyzeMission(mission.id, analyze));
                    actions.appendChild(analyze);
                }
                card.appendChild(actions);
                target.appendChild(card);
            }
        } catch (error) {
            target.replaceChildren(node("p", "sentinel-error", error.message));
        }
    }

    async function loadProposals() {
        const target = $("sentinel_proposals");
        target.replaceChildren(node("p", "", "Carregando propostas..."));
        try {
            const data = await api("/api/sentinel/proposals");
            target.replaceChildren();
            if (!data.proposals.length) {
                target.appendChild(node("p", "", "Nenhuma proposta registrada."));
                return;
            }
            for (const item of data.proposals) {
                const proposal = item.proposal || {};
                const card = node("article", "sentinel-card");
                card.append(
                    node("strong", "", `Proposta #${item.id} · ${item.status} · ${proposal.kind || "sem classificação"}`),
                    node("p", "", proposal.statement || "Proposta sem texto."),
                    node("small", "", `Missão #${item.mission_id} · confiança ${Math.round((proposal.confidence || 0) * 100)}% · ${item.created_at}`)
                );
                const evidence = node("details", "sentinel-details");
                evidence.append(node("summary", "", "Ver evidências e justificativa"));
                evidence.appendChild(node("p", "", proposal.why_useful || "Sem justificativa informada."));
                evidence.appendChild(node("p", "", "Eventos citados: " + ((proposal.source_event_ids || []).join(", ") || "nenhum")));
                card.appendChild(evidence);
                target.appendChild(card);
            }
        } catch (error) {
            target.replaceChildren(node("p", "sentinel-error", error.message));
        }
    }

    async function refreshAll() {
        await Promise.all([refreshRuntime(), loadSettings(), loadMissions(), loadProposals()]);
    }

    button.addEventListener("click", async () => {
        if (busy) return;
        busy = true;
        showPower(enabled ? "Desligando..." : "Iniciando llama.cpp...");
        try {
            const data = await api("/api/sentinel/runtime", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ enabled: !enabled })
            });
            enabled = Boolean(data.enabled);
            showPower((enabled ? "Ativo" : "Desligado") + " · " +
                (data.runtime === "online" ? "llama.cpp online" : "llama.cpp offline") +
                " · " + (data.model_file || "sem modelo .gguf"));
            await loadSettings();
        } catch (error) {
            showPower(error.message, true);
        } finally {
            busy = false;
            button.disabled = false;
        }
    });

    $("sentinel_save_settings")?.addEventListener("click", saveSettings);
    $("sentinel_refresh")?.addEventListener("click", refreshAll);
    $("open_sentinel")?.addEventListener("click", () => {
        if (!dialog.open) dialog.showModal();
        refreshAll();
    });
    $("close_sentinel")?.addEventListener("click", () => dialog.close());
    refreshRuntime();
})();
