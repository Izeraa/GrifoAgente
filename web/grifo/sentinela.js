(() => {
    const button = document.getElementById("sentinel_power_button");
    const status = document.getElementById("sentinel_power_status");
    if (!button || !status) return;
    const dialog = document.getElementById("sentinel_settings");
    document.getElementById("open_sentinel")?.addEventListener("click", () => { if (dialog && !dialog.open) dialog.showModal(); });
    document.getElementById("close_sentinel")?.addEventListener("click", () => dialog?.close());
    let enabled = false;
    let busy = false;
    const show = (message, error = false) => {
        status.textContent = message;
        status.dataset.state = error ? "error" : enabled ? "on" : "off";
        button.textContent = enabled ? "🦅 Desligar Sentinela Grifo" : "🦅 Ligar Sentinela Grifo";
        button.setAttribute("aria-pressed", String(enabled));
        button.disabled = busy;
    };
    async function refresh() {
        try {
            const response = await fetch("/api/sentinel/runtime");
            const data = await response.json();
            if (!response.ok) throw new Error(data.message || "Não foi possível consultar o Sentinela.");
            enabled = Boolean(data.enabled);
            const runtime = data.runtime === "online" ? "llama.cpp online" : "llama.cpp offline";
            const model = data.model_file ? data.model_file : "nenhum .gguf em /guf";
            show((enabled ? "Ativo" : "Desligado") + " · " + runtime + " · " + model);
        } catch (error) {
            show("Não foi possível consultar o estado do Sentinela.", true);
        }
    }
    button.addEventListener("click", async () => {
        if (busy) return;
        busy = true;
        show(enabled ? "Desligando..." : "Iniciando llama.cpp...", false);
        try {
            const response = await fetch("/api/sentinel/runtime", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ enabled: !enabled })
            });
            const data = await response.json();
            if (!response.ok) throw new Error(data.message || "Falha ao alterar o Sentinela.");
            enabled = Boolean(data.enabled);
            const runtime = data.runtime === "online" ? "llama.cpp online" : "llama.cpp offline";
            const model = data.model_file ? data.model_file : "nenhum .gguf em /guf";
            show((enabled ? "Ativo" : "Desligado") + " · " + runtime + " · " + model);
        } catch (error) {
            show(error.message || "Falha ao alterar o Sentinela.", true);
        } finally {
            busy = false;
            button.disabled = false;
        }
    });
    refresh();
})();
