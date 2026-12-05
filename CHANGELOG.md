# Changelog

## Integração de 05/12/2026
Base: versão do ZIP (tomada como código real) sobre o repositório `main` (3 commits, versão anterior).

### Adicionado
- `src/tree.rs`: Árvore com um `.sqlite` por subprojeto, varredura de pasta, numeração § (Indice1–5), funções por arquivo, estado, %, descrição (`note`), subprojeto vinculado (`link`), manifesto.
- `src/llm.rs`: chamada simples ao modelo (análise de arquivos).
- `config.rs`: fontes Llamafile, Ollama, OpenAI, Anthropic, DeepSeek, NVIDIA e remoto genérico; API Key; compatível com a config antiga.
- Rotas `/api/trees*`, `/api/fs/write`, análise em partes que se adapta ao contexto real do servidor, `SendSqlite` (`/prompt`).
- Frontend reorganizado em `web/grifo`, `web/yoagent`, `web/shared`; editor da Árvore com painel do item, importação/geração de `.txt`, botões Numerar §, Subprojeto, Manifesto e Enviar à IA.
- Yoagent: `/editar` e `/aplicar`.
- Documentação, `grifo-config.example.json`.

### Alterado
- `runner.rs`: o modelo e a chave vêm da configuração (antes: fixos para Llamafile).
- `grifo-config.json` é gravado com permissão 600 (Linux).
- `.gitignore` ampliado.

### Removido do pacote (não do seu disco)
`grifo-config.json`, `grifo.sqlite3`, `grifo.log`, `.grifo.pid`.
