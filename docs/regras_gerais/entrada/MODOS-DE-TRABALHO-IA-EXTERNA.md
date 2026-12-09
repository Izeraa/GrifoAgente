# Modos de trabalho da IA externa

## Objetivo

O Grifo deve permitir que uma IA que não nasceu como agente trabalhe diretamente nos arquivos do computador. A inteligência de raciocínio pertence ao modelo escolhido; a capacidade operacional vem das ferramentas, permissões, memória e observabilidade fornecidas pelo Grifo.

O Grifo não deve reduzir artificialmente a capacidade de um modelo pago. Também não deve confundir liberdade de raciocínio com acesso irrestrito ao computador.

## Modos no chat

### Orientado pelo Grifo

É o modo de execução econômica e direcionada.

- O Grifo deve preparar o contexto necessário a partir da memória, da árvore, dos símbolos, do Git e do estado da tarefa.
- Deve entregar um objetivo claro, instruções e critérios de conclusão.
- Deve declarar o que não foi solicitado, evitando revisões gerais e refatorações fora do escopo.
- A IA continua livre para raciocinar e escolher a solução dentro do objetivo e das permissões.
- Verificações necessárias para provar a correção do trabalho continuam permitidas e esperadas.

A montagem automática do pacote de contexto e a persistência completa de tarefas ainda são etapas futuras do Task Intelligence; não devem ser confundidas com a seleção de modo já disponível.

### Liberdade da IA

É o modo de autonomia de abordagem.

- A IA pode explorar, analisar, planejar, decidir a sequência de ferramentas e implementar a solução.
- Não recebe um roteiro obrigatório de indexação ou investigação imposto pelo Grifo.
- Pode executar verificações pertinentes e escolher abordagens diferentes das sugeridas pelo Grifo.
- Não recebe autorização para trabalho fora do pedido só porque está no modo livre.
- Não ganha ferramentas que não estejam habilitadas na interface.

Na primeira implementação, o modo livre aumenta os limites internos do runner para até 32.768 tokens de contexto, 8.192 tokens de saída, 24 rodadas de ferramentas e 20.000 caracteres por resultado de ferramenta. Esses valores são tetos do cliente, não garantias: o modelo, a API, o servidor local e a configuração do runtime podem impor limites menores. A compatibilidade com capacidades declaradas por modelo será evoluída no catálogo.

## Permissões continuam no Grifo

- A raiz de workspace continua definida pelo usuário.
- Ferramentas de escrita só aparecem quando a escrita está habilitada.
- No Modo Grifo, o modo orientado não ativa ferramentas de workspace; no modo livre, o runner respeita as opções atuais de leitura e escrita configuradas pelo usuário. A escrita permanece desligada por padrão.
- No Modo Yoagent, ferramentas continuam disponíveis conforme a configuração atual, e escrita respeita a opção do usuário.
- Não há shell arbitrário.
- O modelo não recebe credenciais do cofre local.
- Selecionar uma IA paga como principal continua sendo uma decisão explícita no Orquestrador. O modo livre não convoca provedores alternativos nem cria cobranças por conta própria.
- O Sentinela registra operações mediadas pelo Grifo quando está ligado. Ele não observa magicamente ferramentas ou agentes que operem fora dos pontos de integração.

## Preservação dos recursos nativos de cada provedor

O modo livre remove o roteiro rígido do Grifo e amplia os tetos internos do runner, mas ainda não significa paridade total com todos os recursos nativos de cada fornecedor. O runner atual constrói `ModelConfig::local` e reconhece pedidos de ferramentas pelo protocolo JSON no texto. Isso é compatível com vários servidores OpenAI-compatible, mas pode não expor recursos específicos de APIs nativas, como formatos próprios de tool calling, controles de raciocínio estendido, cache de prompt ou modalidades adicionais.

A próxima evolução do runner deve selecionar o adaptador nativo correto conforme o tipo de conexão e usar capacidades/limites verificados do modelo. Quando a capacidade for desconhecida, o Grifo não deve inventá-la nem reduzir silenciosamente o modelo a um perfil genérico. O usuário deve poder escolher os parâmetros avançados quando o provedor os oferecer.

## Relação com o Sentinela

O modo livre não desliga nem altera o Sentinela. Quando habilitado, o Sentinela registra os eventos que passam pelas ferramentas mediadas pelo runner. O modo observador não bloqueia o raciocínio da IA. A interpretação dos eventos e os handoffs versionados serão ampliados em etapas.

## Próximas evoluções

1. Context Builder determinístico, com referências e hashes, sem enviar o repositório inteiro.
2. TaskSpec persistida: objetivo, escopo, não-objetivos, passos, critérios, verificações, permissões e modelo escolhido.
3. Prévia do pacote que será enviado ao modelo, permitindo ao usuário conferir o contexto.
4. Estado de trabalho por item: concluído, parcial, pendente, bloqueado ou incerto.
5. Handoff versionado para outra IA continuar sem depender da conversa privada da anterior.
6. Adaptadores de observação para APIs, MCP e processos autorizados, com limites explícitos por adaptador.

## Critério permanente

O Grifo fornece contexto e ferramentas; a IA fornece raciocínio. O usuário mantém autoridade sobre permissões, custos e decisões. A eficiência reduz trabalho repetido, não a capacidade intelectual do modelo.
