#!/usr/bin/env bash
set -Eeuo pipefail

# Baixa o modelo recomendado para o Grifo Sentinela.
# O arquivo é salvo na própria pasta guf, independentemente do diretório
# de onde este script for chamado.

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
DESTINO="$(pwd)"
ARQUIVO="Qwen2.5-0.5B-Instruct-Q4_K_M.gguf"
URL="https://huggingface.co/bartowski/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/${ARQUIVO}"
SHA256="6eb923e7d26e9cea28811e1a8e852009b21242fb157b26149d3b188f3a8c8653"

echo "🦅 Grifo Sentinela — download do modelo"
echo "Destino: ${DESTINO}/${ARQUIVO}"
echo "Tamanho aproximado: 398 MB"
echo

if ! command -v wget >/dev/null 2>&1; then
    echo "Erro: wget não está instalado. Instale com: sudo apt install wget" >&2
    exit 1
fi

if [[ -f "${ARQUIVO}" ]]; then
    ATUAL="$(sha256sum "${ARQUIVO}" | awk '{print $1}')"
    if [[ "${ATUAL}" == "${SHA256}" ]]; then
        echo "O modelo já existe e a verificação SHA-256 passou."
        exit 0
    fi
    echo "Arquivo existente incompleto ou diferente; tentando retomar o download..."
fi

wget -c --show-progress "${URL}" -P "${DESTINO}"

if [[ ! -f "${ARQUIVO}" ]]; then
    echo "Erro: o download não criou o arquivo esperado." >&2
    exit 1
fi

echo
echo "Verificando integridade SHA-256..."
echo "${SHA256}  ${ARQUIVO}" | sha256sum --check --status || {
    echo "Erro: SHA-256 não confere. O arquivo será removido para evitar uso de um modelo corrompido." >&2
    rm -f -- "${ARQUIVO}"
    exit 1
}

echo "Download concluído e verificado!"
echo "Modelo salvo em: ${DESTINO}/${ARQUIVO}"
