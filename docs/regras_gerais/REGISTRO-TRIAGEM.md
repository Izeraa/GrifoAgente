# Registro de triagem documental

**Estado:** [EM ANDAMENTO]  
**Objetivo:** organizar progressivamente o acervo documental já existente sem perder histórico nem quebrar referências.

## Como usar

Registre aqui documentos recebidos em `docs/regras_gerais/entrada/` e documentos legados ainda não classificados que permanecem diretamente em `docs/`.

Antes de mover um arquivo, conferir seu conteúdo, sua relação com o código atual, duplicidades e referências internas. Não classificar apenas pelo nome do arquivo.

## Acervo legado na raiz de docs

**Estado geral:** [EM TRIAGEM]

Há documentos históricos e técnicos diretamente em `docs/`. Eles não foram movidos nesta primeira etapa porque precisam de revisão individual. A raiz deve ser reduzida gradualmente, depois de cada documento receber uma classificação e um destino confirmados.

| Grupo de documentos | Destino candidato | Ação necessária |
|---|---|---|
| Mapas de código, referências de API e modelo de dados | `verdades/` ou `regras_gerais/` | Confrontar com o código atual; separar descrição real de orientação para IAs. |
| Arquitetura, filosofia e identidade | `verdades/`, `futuroproximo/` ou `futurolongo/` | Distinguir decisões confirmadas de visão e propostas. |
| Documentação de bancos (SQL, regras e funções) | `verdades/Database/` | Comparar com schemas e bancos atuais; preservar contratos ainda válidos. |
| Planos, roadmap e evolução | `futuroproximo/` ou `futurolongo/` | Verificar prioridade, estado e se a proposta continua válida. |
| `PLANO-GERENCIAMENTO-BANCOS.md` | `futuroproximo/PLANO-GERENCIAMENTO-BANCOS.md` | [CONCLUÍDO] Realocado; preservado o conteúdo e marcado como planejado. |
| Diagnósticos, revisões e relatórios | `regras_gerais/` ou arquivo histórico | Conferir data, evidências, atualidade e conclusões. |
| Documentos de continuidade e handoff para IAs | `regras_gerais/` ou referência específica | Separar instruções operacionais atuais de registros históricos. |

## Primeira etapa — concluída

- [x] Confirmar que `verdades/`, `futuroproximo/` e `futurolongo/` já existem.
- [x] Criar `regras_gerais/` como área de regras transversais e triagem.
- [x] Definir sinalizadores padronizados.
- [x] Definir a pasta de entrada para documentação não classificada.
- [x] Registrar que o acervo antigo da raiz de `docs/` não deve ser movido em lote.

## Próximas etapas

- [x] Identificar e realocar `PLANO-GERENCIAMENTO-BANCOS.md` para `docs/futuroproximo/`.
- [ ] Inventariar individualmente os demais documentos legados da raiz de `docs/`.
- [ ] Conferir os documentos de banco com os schemas e bancos realmente usados pelo código.
- [ ] Identificar cópias divergentes e links internos que precisam de atualização.
- [ ] Realocar documentos revisados para suas áreas definitivas.
- [ ] Marcar documentos substituídos ou obsoletos sem apagar o histórico.
- [ ] Atualizar os mapas e índices documentais depois da triagem.

## Registro de itens recebidos

| Data | Documento | Origem | Estado | Destino / próximo passo |
|---|---|---|---|---|
| — | Nenhum item novo registrado nesta primeira etapa. | — | — | — |

Atualize este registro sempre que um documento entrar em triagem, mudar de destino ou for concluído.
