# Plano de evolução — Grifo Agent 🦅

Este documento traduz a filosofia do Grifo em decisões de engenharia. Ele complementa o [Roadmap](../ROADMAP.md); não declara como existente aquilo que ainda está planejado.

## 1. Arquitetura em camadas

1. **Interface e integração:** navegador, futura extensão e MCP.
2. **Orquestração:** recebe objetivos, divide etapas, controla permissões e acompanha estados.
3. **Ferramentas determinísticas:** leitura parcial, busca, patch, diff, backup, execução de verificações permitidas.
4. **Memória e catálogo:** arquivos, símbolos, relações, tarefas, decisões e proveniência.
5. **Adaptadores de modelos:** Llamafile, Ollama e provedores compatíveis.

O modelo não deve ser responsável por tarefas mecânicas que o backend pode executar com mais precisão. O backend também não deve fingir raciocínio semântico quando só realizou uma busca textual.

## 2. Contrato das ferramentas

Cada ferramenta deve declarar:
- nome e versão do contrato;
- parâmetros tipados e limites;
- permissões necessárias;
- efeitos colaterais;
- formato de resultado e erros;
- evidência produzida.

Ferramentas de leitura não alteram arquivos. Ferramentas de escrita exigem permissão explícita, caminho autorizado e verificação de versão. Resultados devem ser pequenos e estruturados, sem despejar arquivos completos desnecessariamente.

## 3. Catálogo incremental

Entidades mínimas candidatas:
- projeto e raiz autorizada;
- arquivo e versão/hash;
- símbolo/função e localização;
- relação tipada entre entidades;
- origem da informação (manual, parser, varredura ou modelo);
- tarefa, decisão e operação.

A indexação deve ser incremental e idempotente. Um arquivo inalterado não deve ser reprocessado sem motivo. Exclusões e renomeações precisam atualizar referências sem destruir notas manuais.

## 4. Relações como rede

A hierarquia da árvore registra pertencimento. As arestas registram relações como chamadas, dependências, inclusão e coexistência. Consultas devem funcionar nos dois sentidos: entradas e saídas. Relações simétricas, como coexistência, devem ser tratadas explicitamente como bidirecionais na consulta, sem duplicar indevidamente os dados.

## 5. Ciclo seguro de alteração

1. Entender o pedido e identificar arquivos/símbolos relevantes.
2. Recuperar contexto mínimo e dependências.
3. Propor plano e mudanças.
4. Mostrar diff e solicitar aprovação quando exigido pela política.
5. Verificar hash/versão imediatamente antes de escrever.
6. Criar backup e aplicar alteração atômica.
7. Executar verificações adequadas à linguagem e ao projeto.
8. Registrar resultado, evidências, falhas e próximo passo.
9. Oferecer reversão rastreável.

Falha em uma etapa deve interromper a declaração de sucesso. Um patch aplicado não significa que compilou; compilação não significa que os testes passaram.

## 6. Estratégia de persistência

Não escolher antecipadamente entre um SQLite único e vários. Compartilhar tabelas quando os dados têm ciclo de vida e transações comuns; separar quando isolamento, volume ou responsabilidade justificarem. Entre bancos, usar IDs estáveis e referências verificáveis. Migrações, backup e restauração fazem parte da funcionalidade, não são tarefas posteriores.

## 7. Perfis adaptáveis

A complexidade deve ser selecionável por operação:
- **Direto:** fluxo simples, poucas etapas e baixo custo.
- **Controlado:** plano, diff, backup e validação.
- **Robusto:** análise de dependências, aprovações, auditoria, testes e reversão.

Os perfis não são níveis de qualidade. Todos devem ser corretos; variam em controles, profundidade e custo.

## 8. Métricas de eficácia

Avaliar o Grifo por:
- taxa de tarefas concluídas corretamente;
- alterações desnecessárias evitadas;
- contexto/token consumido por tarefa;
- tempo até primeira ação útil;
- taxa de conflitos detectados antes da escrita;
- cobertura de operações com backup e evidência;
- capacidade de retomar trabalho com outro modelo.

A meta não é maximizar quantidade de agentes, prompts ou tokens. É aumentar a proporção de trabalho correto e verificável por recurso utilizado.
