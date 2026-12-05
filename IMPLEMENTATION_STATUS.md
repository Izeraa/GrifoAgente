# Estado de implementação — Grifo Agent

Referência: branch main, commit 649bb64324cf7ab54cc9d01f24dd317003e2346a, consultado em 05/12/2026.

Legenda: **Implementado no código** significa que há implementação identificável, não que todos os cenários foram testados nesta revisão. **Parcial** indica capacidades incompletas. **Ausente nesta branch** significa que não foi encontrado no inventário remoto. **Não verificado** significa que requer execução/teste não realizado aqui.

| Área | Estado | Evidência / observação |
|---|---|---|
| Backend Rust 2021 | Implementado no código | Cargo.toml, main.rs |
| Servidor Axum local | Implementado no código | main.rs/server.rs, loopback |
| Interface web | Implementado no código | web/ |
| Configuração | Implementado no código | config.rs/server.rs |
| Llamafile | Parcial | ModelConfig::local e teste /models; sem adaptador dedicado |
| Outros provedores | Ausente nesta branch | Sem seleção/adaptadores identificados |
| Streaming SSE | Implementado no código | runner.rs |
| Ferramentas de arquivos | Implementado no código | Yoagent e pasta autorizada |
| Bash do agente | Não disponibilizado | runner.rs |
| Escrita/edição | Parcial | Ferramentas existem, dependem da opção write |
| SQLite | Implementado no código | database.rs, chat_history |
| Memória semântica | Ausente nesta branch | Histórico não equivale a memória semântica |
| Grifo Tree | Ausente nesta branch | src/tree.rs não consta no inventário remoto |
| Handoff dedicado | Ausente nesta branch | src/handoff.rs não consta no inventário |
| llamafile.rs dedicado | Ausente nesta branch | Responsabilidade em runner.rs/server.rs |
| Mascarados | Planejado | Não há sistema modular implementado |
| Professores | Planejado | Não há módulos especialistas implementados |
| Orquestrador | Planejado | Não há controlador dedicado |
| Extensão VS Code | Planejado | Não há extensão no repositório |
| Testes automatizados | Não verificado | cargo test não executado nesta revisão |
| Compilação atual | Não verificado | cargo check não executado nesta revisão |

## Divergência entre cópias

Você informou que uma cópia/ZIP contém database.rs e tree.rs. Porém, a branch remota main consultada lista config.rs, database.rs, main.rs, runner.rs e server.rs em src/, sem tree.rs.

Isso não prova que o trabalho da Tree foi perdido: mostra que as fontes divergem. Compare o ZIP/cópia local com o GitHub e integre cuidadosamente. Não descarte a cópia que contém trabalho adicional.

## Testes exigidos antes de declarar validação

- [ ] cargo fmt -- --check
- [ ] cargo check
- [ ] cargo test
- [ ] Iniciar servidor e abrir interface.
- [ ] Salvar/reiniciar/recarregar configuração.
- [ ] Conectar a um Llamafile real e listar modelos.
- [ ] Enviar conversa e validar SSE.
- [ ] Salvar/carregar histórico SQLite e conferir limite de 60.
- [ ] Testar leitura/listagem dentro da pasta autorizada.
- [ ] Testar ../ e links simbólicos que apontem para fora.
- [ ] Testar escrita/edição desligada e ligada.
- [ ] Testar arquivo grande na rota HTTP e separadamente na ferramenta Yoagent.
- [ ] Testar modelo pequeno com janela compatível com o servidor.
- [ ] Registrar versão do Llamafile, modelo, parâmetros e resultados.

Atualize o estado somente com evidência: caminho/linha, teste executado, resultado e limitações. Compilar não prova integração funcional.
