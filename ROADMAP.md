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
