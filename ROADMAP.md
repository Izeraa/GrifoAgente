# Roadmap

Estados: **Existe** (código presente) · **Planejado** (nada implementado).

## Etapa 0 — Estabilizar (próxima)
- Compilar: `cargo fmt -- --check`, `cargo check`, `cargo test` (hoje não há testes). Corrigir o que aparecer.
- Teste real com Llamafile e, depois, Ollama; registrar o resultado em `docs/PROVIDERS.md`.
- Tirar do Git os arquivos de runtime (ver `docs/RELATORIO-INTEGRACAO.md`).

## Etapa 1 — Consolidar o núcleo
- Camada única de acesso ao SQLite (sem fundir os bancos automaticamente).
- Tree híbrida: a varredura já não apaga notas manuais; falta registrar **origem e data** de cada informação.
- Testes automatizados de `tree.rs` (varredura, numeração, `parse_decl`, `apply_analysis`) e de bloqueio de caminhos.
- Perfil de contexto por modelo, em vez da constante `CONTEXT_TOKENS`.

## Etapa 2 — Handoff (Planejado)
Estado operacional de uma tarefa, separado da Tree: tarefa pedida, passos concluídos, arquivos alterados, decisões, pendências e próximo passo, para retomar com outro modelo. Esboço de schema a validar antes de implementar (`handoff/<tarefa>.sqlite`):
`tasks(id, goal, status, created_at)` · `steps(id, task_id, role, status, evidence, created_at)` · `files(task_id, path, change)` · `decisions(task_id, text, at)`.

## Etapa 3 — Grifo Bridge e MCP (Planejado)
Extensão local para VS Code/VSCodium e, depois, servidor MCP expondo as ferramentas do Grifo. Ver [docs/VSCODE-INTEGRATION.md](docs/VSCODE-INTEGRATION.md).

## Etapa 4 — Mascarados (Planejado)
Personas de prompt sobre a IA do Grifo: Analista de Sistemas, Implementador, Revisor/QA.

## Etapa 5 — Professores (Planejado)
Os mesmos três papéis como módulos reais, com ferramentas e processos próprios, e um **orquestrador em Rust determinístico** (não precisa ser um modelo). Regra: sucesso só com evidência (diff, compilação, teste ou relatório verificável).

Não implementar um sistema grande de agentes antes de concluir as etapas 0 e 1.


## Etapa 1.5 — Workspace eficiente (fundação parcial implementada)
- **Implementado no backend:** leitura de intervalos de linhas (`/api/fs/read-range`) e patch literal único (`/api/fs/patch`), com pasta autorizada, confirmação de escrita, backup e recusa de correspondências ambíguas.
- Integrar essas operações como ferramentas nativas do agente, em vez de depender apenas de instruções em texto.
- Criar busca de arquivos e símbolos com resultados compactos (caminho, linha, assinatura e resumo).
- Indexação incremental: reindexar apenas arquivos alterados, usando tamanho/data/hash e invalidando entradas obsoletas.
- Resolver funções e símbolos por parser quando disponível; fallback textual explícito quando não houver parser.
- Aplicar patches com verificação de versão/hash para evitar sobrescrever alterações concorrentes.
- Registrar tarefas, operações, diffs, backups, validações e resultados com proveniência.

## Etapa 1.6 — Persistência modular
- Avaliar quais módulos precisam de SQLite próprio e quais devem compartilhar o banco existente.
- Definir IDs estáveis e contratos de referência entre bancos; não duplicar conteúdo sem necessidade.
- Implementar catálogo de projeto que relacione raiz autorizada, caminhos, arquivos, símbolos, funções, dependências e bancos especializados.
- Criar migrações e backup/restauração antes de remover estruturas antigas.

## Etapa 1.7 — Execução e validação verificáveis
- Separar resultado proposto, patch aplicado, compilação, testes e QA.
- Criar fluxo de aprovação simples para operações de risco, com diff legível, backup e reversão.
- Não declarar sucesso com base apenas na resposta do modelo.
