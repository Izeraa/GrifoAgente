# Changelog

## Modo Colmeia — 11/12/2026

### Adicionado
- `src/colmeia/`: módulo independente com banco `Database/colmeia.sqlite3` (células, redes, conexões tipadas, IAs por célula, conversa por célula e registro de compartilhamentos) e rotas `/api/colmeia/*`.
- Tela `web/grifo/colmeia.html` (SVG com células hexagonais, conexões por tipo, filtro de rede, painel lateral e conversa), link no sidebar do Grifo e comando `/colmeia`.
- Família `colmeia` no catálogo e no inventário de bancos; trio de docs `colmeia+sql.txt`, `colmeia+regras.txt`, `colmeia+FUNCOES.txt`; `docs/verdades/COLMEIA.md`.

### Observação
- `scripts/gerar-verdades-database.py` já não rodava antes desta mudança (aponta para arquivos que não existem mais). Recebeu a entrada do Colmeia, mas precisa de conserto próprio.

## Modos DIF e LEGO — 10/12/2026

### Adicionado
- `src/modes/`: modos de chat **DIF** (patches estruturados por unidade numerada, conferidos por hash) e **LEGO** (arquivo em blocos SQLite com ID permanente e exportador fiel), com ferramentas de IA, rotas `/api/dif/*` e `/api/lego/*` e opções no seletor de modo das páginas Grifo e Yoagent.
- Família `lego` no catálogo, no inventário de bancos e nos backups.
- Guarda `Host`/`Origin` do servidor local (contra DNS rebinding) e gravação atômica em `/api/fs/write`.

### Alterado
- Tarefas criadas nos modos `dif`/`lego` são gravadas como `free`.

## Orquestrador leve — 07/12/2026

### Adicionado
- Painel central no Modo Grifo para escolher uma IA principal e registrar IAs alternativas opcionais.
- Persistência da seleção global em orchestration_settings no SQLite principal e API GET/PUT /api/orchestration.
- O chat principal respeita a IA principal escolhida e apresenta erro em vez de trocar silenciosamente quando ela está indisponível.
- Documentação dos limites: alternativas ainda não são convocadas automaticamente; paralelismo não é padrão.

### Segurança e compatibilidade
- Credenciais continuam no arquivo local protegido; não são devolvidas ao navegador.
- Configuração antiga permanece como fallback apenas quando nenhuma IA principal foi escolhida.

 Integração de 05/12/2026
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
