GRIFO AGENT — ENTENDIMENTO DOS ÍNDICES §
Versão: 1
Estado: regra conceitual documentada a partir dos exemplos e esclarecimentos do usuário.

1. FINALIDADE
A notação § organiza conhecimento, áreas, projetos e subprojetos. Ela foi pensada para representar estruturas grandes, como uma matéria inteira (por exemplo, Biologia), cuja ramificação pode crescer por muitos níveis.

2. PONTO E RAMIFICAÇÃO
O ponto (.) separa segmentos e indica uma ramificação da notação. Não representa um limite de nível. A estrutura pode continuar conforme a necessidade:

§1.0 Projeto
  §1.1.0 Subprojeto
    §1.1.1 Área/conteúdo
      §1.1.1.0 Nova ramificação
        §1.1.1.1 Conteúdo dessa ramificação
          ...

3. SIGNIFICADO DE .0
O segmento final .0 marca o início de uma ramificação, por exemplo o início de um projeto ou subprojeto. Uma ramificação pode iniciar outras ramificações, sem limite fixo de profundidade.

4. PROFUNDIDADE NÃO É QUANTIDADE DE ÍNDICES
A profundidade do código (quantos segmentos existem separados por ponto) é independente da quantidade de camadas/índices lógicos que o Grifo usa para classificar elementos. Não se deve criar cinco níveis obrigatórios nem limitar uma árvore a cinco segmentos. Na prática, duas ou três dimensões lógicas podem ser suficientes para classificar projetos e subprojetos; isso não limita a profundidade da ramificação.

5. SEPARAÇÃO DA TREE
- Índice estrutural 1: representa a organização estrutural/abrangente definida para a Tree.
- Índices lógicos: classificam e relacionam semanticamente os elementos.
- tree_nodes.parent_id: hierarquia física/visual dos nós na Tree.
- Código §: notação de ramificação lógica.
Essas dimensões podem se relacionar, mas não são intercambiáveis. Não derivar automaticamente uma da outra.

6. REGRAS DE IMPLEMENTAÇÃO
- Aceitar códigos com um ou mais segmentos numéricos separados por ponto.
- Não impor profundidade máxima fixa.
- Cada segmento aceita até 9 dígitos; o código completo aceita até 1024 caracteres para manter um limite defensivo de entrada.
- Preservar zeros, especialmente o segmento .0.
- Rejeitar segmentos vazios, caracteres não numéricos e pontos no início/fim.
- Não inferir automaticamente relações pai/filho apenas removendo o último segmento.
- Não confundir quantidade de camadas lógicas com profundidade da ramificação.
- Não alterar nem migrar dados SQLite existentes para aplicar esta regra: o schema atual já armazena o código em TEXT.

7. EXEMPLO DE PROFUNDIDADE
§1.0
§1.1.0
§1.1.1.0
§1.1.1.1.0
§1.1.1.1.1.0
A sequência é ilustrativa: demonstra que a profundidade pode continuar, não define uma numeração obrigatória para todos os projetos.

8. LIMITES DO ENTENDIMENTO ATUAL
O significado geral do ponto e do segmento final .0 está documentado. Regras mais específicas de sucessão numérica, reutilização de códigos e associação entre as camadas lógicas e as portas SVG não devem ser inventadas; precisam seguir exemplos e decisões explícitas do usuário.
