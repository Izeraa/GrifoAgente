# Modo Colmeia

Ambiente visual para organizar **células** de trabalho e a colaboração entre IAs.
Base conceitual: conversa de 10/12/2026 (documento "Modo Colmeia — Conceito e arquitetura inicial").
Este arquivo descreve o que **existe no código**; o que ainda é pergunta aberta está no fim.

## Onde está
| Parte | Arquivo |
|---|---|
| Banco, regras e todo o SQL | `src/colmeia/store.rs` |
| Rotas HTTP `/api/colmeia/...` | `src/colmeia/routes.rs` |
| Tela (SVG) | `web/grifo/colmeia.html`, `colmeia.css`, `colmeia.js` |
| Acesso | sidebar do Modo Grifo (🐝 Modo Colmeia) ou `/colmeia` no chat |
| Banco | `Database/colmeia.sqlite3` (catálogo: `colmeia`) |
| Docs do banco | `docs/verdades/Database/colmeia+sql.txt`, `colmeia+regras.txt`, `colmeia+FUNCOES.txt` |

## Vocabulário implementado
- **Colmeia** (`colmeia_ambientes`): ambiente que reúne células, redes e conexões. Um arquivo guarda várias.
- **Célula** (`colmeia_celulas`): unidade de trabalho com título, **função** (o que faz), **índice** opcional e estado `ativa`/`arquivada`. Não é uma IA.
- **Prévia de conversa**: o grafo inclui as últimas mensagens de usuário e IA (até 180 caracteres cada) para desenhá-las de forma compacta dentro do hexágono. A prévia é somente leitura; clicar nela abre o histórico completo da célula. O histórico integral continua em `colmeia_mensagens`.
- **IA** (`colmeia_celula_ias`): zero, uma ou várias por célula; a mesma IA pode estar em várias células com papéis diferentes.
- **Rede** (`colmeia_redes` + `colmeia_rede_celulas`): agrupamento lógico N:N. Uma célula participa de várias redes sem cópia; rede não é pasta.
- **Conexão** (`colmeia_conexoes`): `origem <tipo> destino`, com tipo `recebe`, `envia`, `depende_de`, `revisa` ou `colabora_com`.

## Princípios que o código garante (todos com teste)
1. **Posição na tela não é lógica.** `x, y, largura, altura, cor` ficam em `colmeia_celula_layout`. Arrastar só grava aí.
2. **Nada circula por padrão.** Conexão nasce com `compartilha='nada'`. O usuário libera um tipo (mensagem, resumo, artefato, resultado, referência, seleção) e só então é possível registrar um envio, que fica em `colmeia_compartilhamentos` (de, para, tipo, conteúdo, origem, data).
3. **A Colmeia não executa IAs.** Não chama provedores, não escreve no Tree, não substitui o Orquestrador. Ela organiza e registra.
4. **Uma Colmeia nunca mistura células de outra** (chaves compostas no banco).

## Decisões de modelagem (hipóteses, revisáveis)
- Quem fornece o conteúdo: `envia` → origem; `recebe`, `revisa`, `depende_de` → destino; `colabora_com` é bilateral (guardado com origem < destino).
- `depende_de` não admite ciclo; os demais admitem.
- "Modo Chat" × "Modo Single IA" não é gravado: é derivado (1 IA distinta = single_ia; 2+ = chat).
- A função pode mudar; cada mudança entra em `colmeia_celula_funcoes`.
- Célula que já compartilhou conteúdo não é excluída, só arquivada (preserva a auditoria).
- `provider_id` da IA é referência lógica a `providers.sqlite3`, ainda não validada.

## Questões em aberto (do documento conceitual)
Convenção de índices · quais conexões disparam execução · autorização de contexto além do tipo liberado por conexão · várias IAs em paralelo na mesma célula e conflito de respostas · integração com AntHAT/Sentinela/Orquestrador e histórico.

## Como testar
`cargo test colmeia` (19 testes: regras do banco e fluxo HTTP). A tela foi exercitada com um servidor real e um DOM simulado (jsdom); não foi aberta em navegador de verdade.
