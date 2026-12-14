# Grifo Sandbox — Fundação arquitetural

**Estado:** proposta arquitetural. Não implementado.

## 1. Objetivo

Fornecer ambientes isolados e reutilizáveis nos quais IAs e aplicações possam executar ferramentas, compiladores, testes e comandos sem exigir que todas essas ferramentas estejam instaladas no sistema hospedeiro.

O Sandbox abstrai a implementação interna do runtime. O cliente utiliza um contrato de API estável e não precisa saber se o runtime foi escrito em C, Rust ou outra linguagem.

## 2. Limite de responsabilidade

O Sandbox gerencia ambientes, processos, recursos, isolamento e resultados de execução. Ele não é um agente de IA, não escolhe como uma IA deve trabalhar e não pertence exclusivamente ao Grifo Agent.

Grifo Agent, MuseCpp e aplicações externas são clientes potenciais da API.

## 3. Runtime e interface

A linguagem preferencial do runtime principal é C. Essa é uma decisão de direção, não uma implementação existente.

A API deverá permitir, conforme os recursos implementados:
- criar, iniciar, consultar, encerrar e destruir ambientes;
- executar comandos com argumentos estruturados;
- definir diretório de trabalho, variáveis permitidas e limites;
- obter stdout, stderr, código de saída e estado;
- identificar o ambiente e a operação que produziram cada resultado.

O cliente não deve precisar de um terminal interativo. Um terminal poderá ser um cliente opcional da API, não o núcleo do produto.

## 4. Isolamento Linux

Avaliar e implementar de forma explícita os mecanismos adequados, incluindo namespaces, cgroups, montagem de filesystem, controle de capacidades e seccomp.

Contêineres compartilham o kernel do hospedeiro e não constituem, por si só, uma fronteira perfeita contra código hostil. O modelo de ameaça, os privilégios e os limites precisam ser documentados e testados. Para workloads de maior risco, avaliar uma camada de virtualização adicional.

## 5. Ambientes e persistência

Um ambiente poderá permanecer ativo entre várias chamadas da API durante uma sessão. Isso não significa persistência após reinicialização.

Avaliar tmpfs para filesystem temporário, com limites explícitos. tmpfs pode utilizar swap conforme a configuração do Linux; portanto, não prometer RAM física exclusiva.

Caches e dados que precisem sobreviver ao ciclo de vida do ambiente poderão usar armazenamento persistente configurável. O código do projeto, cache e dados temporários devem ter políticas distintas.

## 6. Compartilhamento entre IAs

Um mesmo ambiente de projeto poderá ser compartilhado por várias IAs. O controle de acesso deverá distinguir leitura, execução e escrita.

A implementação deverá considerar concorrência, operações simultâneas, conflitos de arquivos, identidade do cliente e trilha de auditoria. Compartilhar um ambiente não significa permitir acesso irrestrito ou escrita simultânea sem coordenação.

## 7. SQLite e pilha de execução

O Sandbox terá banco(s) SQLite próprios, com schema, migrações, integridade e documentação dentro desta pasta.

A pilha solicitada é uma estrutura LIFO de execução. Não presumir que ela seja uma fila de tarefas, um escalonador ou um sistema de distribuição. Definir precisamente o significado de push, pop, estados e recuperação antes de implementar.

Operações de aquisição e retirada devem ser transacionais para evitar que clientes concorrentes retirem a mesma entrada. O histórico de execução deve permitir rastrear cliente, ambiente, comando, horário e resultado sem confundir histórico com itens ainda presentes na pilha.

## 8. Autonomia do repositório

A futura extração para um repositório independente não deverá exigir mudanças conceituais ou renomeações de caminhos internos. Dependências e ferramentas de build devem ser declaradas pelo próprio Sandbox. Integrações externas devem usar a API pública.

## 9. Regra de mudança

Novos módulos podem ser propostos e desenvolvidos isoladamente. Alterações em módulos existentes, mudanças de contrato e integrações com Grifo Agent, MuseCpp ou Sentinela exigem autorização explícita do responsável pelo projeto.

## 10. Estado verificável

Este documento registra intenções e decisões iniciais. Não comprova que qualquer funcionalidade foi implementada, compilada, testada ou auditada.
