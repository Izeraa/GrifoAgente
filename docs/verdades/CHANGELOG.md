# Changelog\n\n## Orquestrador leve — 07/12/2026\n\n### Adicionado\n- Painel central no Modo Grifo para escolher uma IA principal e registrar IAs alternativas opcionais.\n- Persistência da seleção global em orchestration_settings no SQLite principal e API GET/PUT /api/orchestration.\n- O chat principal respeita a IA principal escolhida e apresenta erro em vez de trocar silenciosamente quando ela está indisponível.\n- Documentação dos limites: alternativas ainda não são convocadas automaticamente; paralelismo não é padrão.\n\n### Segurança e compatibilidade\n- Credenciais continuam no arquivo local protegido; não são devolvidas ao navegador.\n- Configuração antiga permanece como fallback apenas quando nenhuma IA principal foi escolhida.\n\n Integração de 05/12/2026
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


## Leitura de arquivos — Sistema

- A ferramenta `read_file` passou a usar `system::filesystem::read_text_page_streaming` para arquivos textuais regulares.
- Leitura em blocos de 64 KiB; limite de 50 MB por arquivo, 64 KiB por página e 16 KiB por linha; contagem total de linhas e cancelamento entre blocos.
- Linhas e páginas cortadas são sinalizadas explicitamente. Imagens continuam usando o leitor especializado do Yoagent.
- CI 129 no commit `0781e4e`: formatação, compilação e 151 testes passaram.
