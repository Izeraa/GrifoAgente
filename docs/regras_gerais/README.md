# Regras gerais de documentação do Grifo Agent

**Estado:** [CONCLUÍDO]  
**Escopo:** organização documental; não descreve implementação de módulos do Grifo.

Esta pasta reúne regras que valem para toda a documentação, convenções compartilhadas e materiais que ainda precisam ser classificados. Ela também funciona como ponto de entrada para documentos recebidos de outras IAs ou encontrados fora de lugar.

## Áreas oficiais

- `docs/verdades/`: fatos confirmados no estado real do projeto. Toda afirmação técnica deve ter evidência identificável (código, schema, teste, arquivo ou inspeção).
- `docs/futuroproximo/`: trabalho planejado para as próximas etapas. Planejamento não é implementação.
- `docs/futurolongo/`: ideias, pesquisas e arquitetura de horizonte distante. Hipóteses não são decisões definitivas.
- `docs/regras_gerais/`: regras transversais, padrões documentais, decisões que afetam várias áreas e triagem de materiais ainda não classificados.
- `docs/regras_gerais/entrada/`: área de recebimento temporário. É permitido depositar aqui documentação desorganizada, duplicada, incompleta ou ainda não compreendida.

## Sinalizadores padronizados

Use os sinalizadores no cabeçalho do documento, preferencialmente na linha **Estado**. Não é necessário colocar o sinalizador no nome do arquivo.

| Sinalizador | Significado |
|---|---|
| `[EM TRIAGEM]` | Documento recebido; conteúdo, origem ou destino ainda precisam ser avaliados. |
| `[NÃO VERIFICADO]` | Informação registrada, mas ainda não confrontada com evidências suficientes. |
| `[PLANEJADO]` | Proposta aceita para planejamento; ainda não está em execução. |
| `[EM ANDAMENTO]` | Trabalho de documentação ou implementação efetivamente iniciado. Dizer qual dos dois no próprio documento. |
| `[BLOQUEADO]` | Não pode avançar até resolver uma dependência ou impedimento descrito. |
| `[EM REVISÃO]` | Conteúdo produzido e aguardando conferência. |
| `[CONCLUÍDO]` | O trabalho descrito foi concluído. Se for uma afirmação sobre o software, a implementação também precisa ter sido verificada. |
| `[OBSOLETO]` | O documento não deve mais orientar trabalho atual, mas é preservado por histórico. |
| `[SUBSTITUÍDO]` | Existe um documento sucessor; registrar o caminho do sucessor. |

### Regra essencial sobre conclusão

O sinalizador descreve o estado do documento ou da atividade indicada, não concede verdade automática ao conteúdo.

- Documento escrito não significa funcionalidade implementada.
- Código existente não significa comportamento testado.
- Compilação bem-sucedida não significa teste funcional aprovado.
- Uma verdade só recebe [CONCLUÍDO] quando suas afirmações foram verificadas dentro do escopo declarado.
- Se a verificação for parcial, registrar exatamente o que foi e o que não foi verificado.

## Regras para receber e organizar documentos

1. Qualquer IA ou colaborador pode colocar material ainda desorganizado em `entrada/`.
2. Ao receber, preservar o conteúdo original. Não apagar nem reescrever silenciosamente.
3. Registrar origem, data de recebimento quando conhecida, assunto, estado e possíveis duplicidades.
4. Ler e comparar com o código e com documentos existentes antes de classificar.
5. Separar fatos confirmados, decisões do usuário, propostas, hipóteses e dúvidas.
6. Definir o destino adequado: verdades, futuro próximo, futuro longo ou regras gerais.
7. Antes de mover ou consolidar, procurar referências e links que possam ser afetados.
8. Ao substituir um documento, manter uma nota no local antigo apontando para o sucessor, quando necessário.
9. Em caso de conflito, não escolher por conta própria. Registrar a divergência e solicitar decisão ou evidência.
10. Não transformar uma ideia discutida em compromisso de implementação sem decisão explícita.

## Cabeçalho recomendado

```text
Título:
Estado: [EM TRIAGEM]
Classificação: regras gerais | verdade | futuro próximo | futuro longo
Origem:
Última verificação:
Evidências:
Pendências:
Documento relacionado:
```

Campos desconhecidos devem ser indicados como "não identificado", nunca inventados.

## Princípio de organização

A pasta de regras gerais pode conter bastante material temporariamente. Isso é preferível a classificar incorretamente uma informação. Porém, ela não deve virar um depósito permanente sem índice: todo material em triagem deve aparecer no registro de triagem e ter próximo passo explícito.
