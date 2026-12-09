# Fundação dos módulos AntHAT, Handoff e OctopusHAT

**Data:** 09/12/2026  
**Estado:** módulos criados e registrados no ponto de entrada Rust; integração com os fluxos existentes ainda não realizada.

## Objetivo

Separar responsabilidades centrais do Grifo em módulos independentes antes de conectá-los. Nesta etapa, os módulos definem contratos e regras de domínio, sem abrir bancos, chamar modelos ou alterar o comportamento do runner.

## Módulos criados

### `src/ant_hat.rs` — AntHAT

Responsabilidade: coordenação da missão pertencente ao Grifo.

Contém:
- `MissionIntent`: objetivo, modo, escopo, não-objetivos, critérios e verificações.
- `MissionStatus`: estados tipados da missão.
- `MissionControl`: identidade da tarefa, proprietário e estado.
- validação do objetivo/limites e regras de transição.

As transições foram alinhadas às regras atualmente existentes em `task_intelligence.rs`. A persistência continua no módulo antigo nesta etapa; não há novo banco ou tabela.

### `src/handoff.rs` — Handoff

Responsabilidade: contrato canônico de transferência de contexto, independente do executor.

Contém:
- identificador de formato `grifo.handoff`;
- versão própria de schema;
- missão com proprietário Grifo;
- executor anterior como metadado opcional;
- progresso, concluídos, pendências e bloqueios;
- evidências com origem e indicação de verificação;
- referências de artefatos e hashes;
- referências de contexto;
- validação estrutural mínima.

O módulo não renderiza prompts nem lê/escreve `work_task_handoffs`. A persistência atual de snapshots permanece em `task_intelligence.rs`; a conversão entre o snapshot legado e o novo contrato será uma integração futura com migração compatível.

### `src/octopus_hat.rs` — OctopusHAT

Responsabilidade: representar e organizar conhecimento com proveniência.

Contém:
- fontes tipadas: Árvore, índices, símbolos, Git, histórico, tarefas, Sentinela, documentação de bancos, catálogo, schema e inspeção SQLite, entrada humana, declaração de executor e inferência do Grifo;
- níveis de confiabilidade que distinguem informação documentada, confirmação, observação, histórico não revalidado, inferência e desconhecido;
- referências de origem/revisão;
- itens e pacotes de conhecimento;
- validação de identidade, referências, tags, conteúdo e limites agregados;
- inserção sem sobrescrita silenciosa de IDs duplicados;
- registro explícito de fontes/resultados omitidos.

**Distinção obrigatória:** `Documented` significa que a informação foi declarada em um documento. Não significa que o comportamento atual foi observado. `Observed` significa que o Grifo observou diretamente um evento ou estado. `Confirmed` exige uma fonte verificada que sustente explicitamente a afirmação. Uma regra escrita em TXT não pode ser promovida automaticamente a observação ou confirmação.

Fontes específicas de banco:
- `DatabaseDocumentation`: arquivos TXT de `docs/verdades/Database/`;
- `DatabaseCatalog`: catálogo declarativo no código;
- `DatabaseSchema`: estrutura física observada no SQLite;
- `DatabaseInspection`: resultados diretos de verificações como `integrity_check` e `foreign_key_check`.

Limites atuais: 512 itens, 64 KiB por conteúdo, 1 MiB de conteúdo agregado, 32 tags por item e 128 justificativas de omissão. Esses limites protegem o pacote em memória; não são limites do banco. Não cria outro banco de conhecimento. A futura integração deverá consultar as fontes existentes e preservar suas referências, sem duplicar os dados.

## Limites desta etapa

- Os três módulos são registrados em `src/main.rs`.
- Os arquivos seguem a convenção Rust em snake_case: `ant_hat.rs`, `handoff.rs`, `octopus_hat.rs`.
- Não foram adicionadas dependências.
- Não foram criadas tabelas nem bancos.
- Não foram alterados endpoints, comandos de chat ou despacho de modelos.
- Não há conexão automática entre AntHAT, Handoff, OctopusHAT, Sentinela e Task Intelligence.
- Foram adicionados testes unitários locais aos contratos e regras de domínio. A execução do build/teste ainda precisa ser confirmada em ambiente Rust.

## Próximas conexões recomendadas

1. AntHAT deve passar a coordenar tarefas já persistidas por Task Intelligence, sem criar um segundo ciclo de vida concorrente.
2. Handoff deve converter o contexto atual para `HandoffSnapshot` e persistir o JSON versionado em `work_task_handoffs`, mantendo leitura dos snapshots antigos.
3. OctopusHAT deve primeiro aprender a localizar e interpretar os documentos TXT de bancos, preservando a classificação `Documented`. Depois, deve comparar as declarações com catálogo, schema e inspeções reais em modo somente leitura.
4. Em seguida, OctopusHAT deve montar `KnowledgeBundle` a partir de consultas existentes à Árvore, índices, Git, histórico e Sentinela, sem assumir que informação histórica ou inferida é fato confirmado.
5. Só depois dessas conexões deve ser criado o adaptador que transforma o contrato canônico em pacote específico para cada executor.

## Princípio preservado

**A missão pertence ao Grifo. O executor é substituível. O conhecimento mantém sua proveniência. O Handoff transporta o estado, não a identidade do modelo.**
