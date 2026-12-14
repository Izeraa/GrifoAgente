# Grifo Sandbox — Roadmap inicial

**Estado:** planejamento; nenhuma etapa marcada como concluída.

## Etapa 0 — Contratos e modelo de ameaça
- Definir API e ciclo de vida dos ambientes.
- Definir modelo de ameaça e limites do isolamento.
- Definir formatos de configuração e resultados.
- Definir semântica da pilha LIFO e concorrência.
- Documentar dependências do Linux e permissões necessárias.

## Etapa 1 — Runtime mínimo
- Processo de controle em C.
- Criação e encerramento de processos filhos.
- Captura de stdout, stderr e código de saída.
- Timeout e encerramento de processos descendentes.
- Testes automatizados sem executar código não confiável.

## Etapa 2 — Isolamento
- Namespaces e filesystem isolado.
- Limites de recursos por cgroups.
- Redução de privilégios e capacidades.
- Política seccomp.
- Testes negativos de isolamento e acesso ao hospedeiro.

## Etapa 3 — API e ambientes persistentes
- API local autenticada/autorizada.
- Ambientes que sobrevivem entre chamadas.
- Filesystem temporário com limites.
- Gestão de ciclo de vida e limpeza após falhas.

## Etapa 4 — SQLite próprio
- Schema e migrações documentados.
- Pilha LIFO transacional.
- Registro de operações e resultados.
- Testes de concorrência e recuperação.

## Etapa 5 — Compartilhamento
- Identidade de clientes.
- Permissões de leitura, execução e escrita.
- Proteção contra conflitos de edição.
- Auditoria por cliente e ambiente.

## Etapa 6 — Ambientes de desenvolvimento
- Imagens/ambientes reproduzíveis para C, C++, Rust e outras linguagens.
- Ferramentas e versões declaradas por ambiente.
- Cache configurável.
- Não exigir compiladores no hospedeiro para compilar dentro dos ambientes.

## Etapas futuras
- Snapshots e restauração.
- Ambientes paralelos.
- Integrações com clientes externos.
- Avaliação de virtualização para workloads de alto risco.

## Critério de conclusão

Uma etapa só poderá ser marcada como concluída quando houver implementação, testes apropriados e evidências documentadas. Planejamento não equivale a implementação.
