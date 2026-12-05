# Relatório de integração — 05/12/2026

Base adotada: **a versão do ZIP**, declarada pelo dono como a versão real. O GitHub (`main`, 3 commits) é a referência anterior.

## 1. Comparação GitHub × pacote

**Limite desta comparação:** não foi possível clonar o repositório nem fazer *diff* de conteúdo (sem rede no ambiente de execução; o GitHub limitou as consultas). Só a página principal e o README do GitHub foram lidos; os demais `.md` dele **não foram lidos**. Tamanhos iguais não provam conteúdo idêntico. Faça `git diff` antes de publicar.

| Grupo | Itens |
|---|---|
| Só no GitHub (pela listagem) | `ARCHITECTURE.md`, `IMPLEMENTATION_STATUS.md`, `ROADMAP.md`, `CHANGELOG.md`, `docs/VSCODE-INTEGRATION.md`, `README.md`, `Arquivo de texto.sh`, `web/script.js`, `web/style.css` e imagens soltas em `web/`; arquivos de runtime versionados (`.grifo.pid`, `grifo-config.json`, `grifo.log`, `grifo.sqlite3`) |
| Só no pacote | `src/tree.rs`, `src/llm.rs`, `web/grifo/`, `web/yoagent/`, `web/shared/`, `web/_antigos/`, `grifo-config.example.json`, `docs/*` |
| Nos dois, diferentes | `src/config.rs`, `src/server.rs`, `src/main.rs`, `src/runner.rs`, `readme.txt` |
| Mesmo tamanho (conteúdo não verificado) | `src/database.rs`, `Cargo.toml`, `Cargo.lock`, `run.sh` |

Os `.md` deste pacote **substituem** os de mesmo nome do GitHub, que descrevem a versão anterior. Mescle à mão o que valer a pena.

## 2. Decisões
- Código: o do pacote prevalece. O `runner.rs` só mudou na criação do modelo (URL, nome do modelo, chave).
- **Handoff não existe** neste código (sem `handoff.rs`, sem módulo no `main.rs`). Não foi criado nada fictício: está no roadmap.
- `web/_antigos/`: nenhum arquivo ativo o referencia; mantido até decisão do dono.
- Bancos **não** foram fundidos nem migrados.
- `grifo-config.json` agora é gravado com permissão 600.

## 3. Arquivos
- **Adicionados:** `README.md`, `ARCHITECTURE.md`, `IMPLEMENTATION_STATUS.md`, `ROADMAP.md`, `CHANGELOG.md`, `docs/*`, `grifo-config.example.json`.
- **Modificados:** `.gitignore`, `readme.txt` (aviso no topo), `src/server.rs` (permissão 600).
- **Fora do pacote** (continuam no seu disco): `grifo-config.json` (continha só `agent_folder` e `llamafile_url`, sem API Key, mas com caminho/IP pessoais), `grifo.sqlite3`, `grifo.log`, `.grifo.pid`.

## 4. Testes
| Verificação | Resultado |
|---|---|
| `cargo fmt -- --check`, `cargo check`, `cargo test` | **NÃO EXECUTADO** (sem `cargo` no ambiente) |
| Iniciar o servidor em `127.0.0.1:3000`, rotas reais da API | **NÃO EXECUTADO** |
| Leitura/escrita real do SQLite pelo Rust, migração `ALTER TABLE` | **NÃO EXECUTADO** (o SQL foi exercitado via Python/`sqlite3`, que não é o Rust) |
| Bloqueio de `../` e symlinks | **NÃO EXECUTADO** |
| Llamafile / Ollama / OpenAI / Claude / DeepSeek / NVIDIA com servidor real | **NÃO EXECUTADO** |
| `node --check` em todos os `.js` | OK |
| Navegador automatizado (Playwright) contra servidor de teste em Python: Árvore (criar, numerar §, subprojeto, voltar), painel do item, análise simulada, importar/gerar `.txt`, `SendSqlite`, tela de configuração | OK |
| Conferência estática de chaves/parênteses nos `.rs` | OK (não substitui compilar) |
| Busca de segredos no frontend; referências ao `_antigos`; rotas do frontend × rotas do backend | OK: nada encontrado; sem referências; todas existem |

## 5. Problemas restantes
1. **Compilação do Rust não verificada.** É o primeiro passo.
2. Sem autenticação nas rotas `/api/*` (só `127.0.0.1`).
3. `CONTEXT_TOKENS = 8192` fixo; o servidor pode ter contexto menor.
4. Provedores: só implementados; *tool calling* e streaming fora do Llamafile não verificados.
5. Tree: falta registrar origem/data; sem testes automatizados; migração por `ALTER TABLE` sem teste em cópia real.
6. Vários `.md` do GitHub não foram lidos e serão substituídos.
7. Arquivos `.bak` do `/aplicar` ficam na pasta do projeto (ignorados pelo `.gitignore`).

## 6. Limpar o GitHub (não executado)
O `.gitignore` não remove arquivos já rastreados. Na sua cópia do repositório:

```
git rm --cached .grifo.pid grifo-config.json grifo.log grifo.sqlite3
git commit -m "chore: parar de versionar arquivos locais"
```

Isso preserva os arquivos no disco. Eles continuam no **histórico** público; confira o `grifo-config.json` **do GitHub** (não lido aqui) e, se houver chave real, revogue-a. Limpar histórico é decisão sua; não faça `force push` sem avaliar.

## 7. Compilar e executar no Kubuntu
```
sudo apt install build-essential pkg-config
# Rust: instale com o rustup (https://rustup.rs)
cd GrifoAgente3
cargo check
cargo build          # com 4 GB de RAM, use: cargo build -j 2 se travar
chmod +x run.sh && ./run.sh 1
```
Abra `http://127.0.0.1:3000`. Para o Llamafile, inicie-o com contexto adequado (ex.: `-c 8192`).
