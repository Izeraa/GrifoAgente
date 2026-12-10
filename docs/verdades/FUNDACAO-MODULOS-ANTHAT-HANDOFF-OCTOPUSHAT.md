# Fundação dos módulos AntHAT, Handoff e OctopusHAT

**Data:** 09/12/2026  
**Estado:** módulos registrados; integração inicial AntHAT↔Handoff implementada e validada por CI. A integração com OctopusHAT e os adaptadores específicos por executor permanecem pendentes.

## Objetivo

Separar responsabilidades centrais do Grifo em módulos independentes. AntHAT administra tarefas e seu ciclo de vida; Handoff transforma contexto em snapshots canônicos e os persiste no banco existente; OctopusHAT organiza conhecimento com proveniência. Nenhum desses módulos deve depender da identidade de um modelo executor.

## Módulos criados

### `src/ant_hat.rs` — AntHAT

Responsabilidade: coordenação da missão pertencente ao Grifo.

Contém:
- `MissionIntent`: objetivo, modo, escopo, não-objetivos, critérios e verificações.
- `MissionStatus`: estados tipados da missão.
- `MissionControl`: identidade da tarefa, proprietário e estado.
- validação do objetivo/limites e regras de transição.

As transições preservam as regras do ciclo de vida já existentes. AntHAT continua sendo a autoridade única sobre estados e persistência das tarefas; a montagem do contexto é entregue ao Handoff para criação de snapshots. Não existe mais `task_intelligence.rs` como autoridade paralela.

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

O módulo transforma o contexto reunido pelo AntHAT em `HandoffSnapshot`, valida o contrato e lê/grava versões em `work_task_handoffs` no banco existente `work_tasks.sqlite3`. O JSON canônico tem versão de schema própria, independente do contador `version` da tabela. Snapshots antigos continuam legíveis como JSON legado; não são reescritos nem apagados.

O contrato preserva a missão pertencente ao Grifo, histórico de estados, continuidade do Sentinela, contexto de projeto e memória histórica com sua proveniência. O campo textual `packet` não é copiado para o contrato canônico. `render_text` é uma projeção neutra de apresentação, não uma instrução específica para GPT, Qwen ou outro executor.

A integração atual não inventa decisões, progresso concluído ou executor anterior quando essas informações não estão presentes nas fontes. Os campos correspondentes permanecem vazios/opcionais até haver uma fonte estruturada confiável.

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
- AntHAT já entrega o contexto da missão ao Handoff; Handoff já persiste e lista snapshots canônicos. A conexão com OctopusHAT, adaptadores específicos por executor e retomada de versão ainda não está concluída.
- Os testes de contrato e regras passaram no GitHub Actions, run #22: formatação, compilação e 119 testes aprovados. A validação foi remota, não executada localmente.

## Próximas conexões recomendadas

1. Concluído: AntHAT coordena as tarefas e é a autoridade única sobre seu ciclo de vida; não existe uma segunda autoridade Task Intelligence.
2. Concluído nesta etapa: Handoff converte o contexto atual para `HandoffSnapshot`, persiste JSON versionado em `work_task_handoffs` e mantém leitura dos snapshots antigos.
3. OctopusHAT deve primeiro aprender a localizar e interpretar os documentos TXT de bancos, preservando a classificação `Documented`. Depois, deve comparar as declarações com catálogo, schema e inspeções reais em modo somente leitura.
4. Em seguida, OctopusHAT deve montar `KnowledgeBundle` a partir de consultas existentes à Árvore, índices, Git, histórico e Sentinela, sem assumir que informação histórica ou inferida é fato confirmado.
5. Criar adaptadores específicos por executor e mecanismos de leitura/retomada de versões, sempre projetando a partir do contrato canônico.

## Princípio preservado

**A missão pertence ao Grifo. O executor é substituível. O conhecimento mantém sua proveniência. O Handoff transporta o estado, não a identidade do modelo.**
