# Memória Histórica e Contextual do Grifo

## Objetivo

Manter o histórico fora do workspace do projeto para que uma IA executora não receba automaticamente conversas antigas, hipóteses abandonadas ou decisões obsoletas ao obter acesso aos arquivos de trabalho.

O projeto contém o estado atual dos arquivos. A memória externa contém registros históricos e materiais auxiliares. O Grifo seleciona o que deve entrar no pacote de contexto.

## Localização no Linux

Para um workspace chamado `WolfStorm`, a memória fica em:

```text
~/Documentos/GrifoAgente/WolfStorm/
├── Historico/
│   ├── Conversas/
│   ├── Sessoes_IA/
│   ├── Decisoes_Antigas/
│   └── Tarefas_Concluidas/
├── Memoria/
│   ├── Conhecimento_Confirmado/
│   ├── Hipoteses/
│   ├── Decisoes_Atuais/
│   └── Pendencias/
├── Contextos/
│   ├── Contextos_Enviados/
│   └── Contextos_Recuperados/
└── Indices/
```

O nome do projeto é derivado do diretório do workspace autorizado. A pasta externa não é adicionada ao workspace nem exposta pelas ferramentas comuns de leitura/escrita do projeto.

Se `XDG_DOCUMENTS_DIR` estiver definido com um caminho absoluto, ele é usado; caso contrário, o Grifo usa `~/Documentos`.

## Histórico de conversas

O frontend mantém o histórico recente no navegador e no mecanismo de histórico já existente. Em paralelo, cada sessão é arquivada em `Historico/Conversas/<session_id>.json`.

- Cada sessão tem identificador próprio.
- Atualizações da mesma sessão substituem o snapshot anterior, evitando gravar uma cópia completa a cada mensagem.
- Ao iniciar uma nova conversa, um novo identificador é criado.
- Os arquivos são gravados de forma atômica e recebem permissões privadas no Linux (diretórios 0700 e arquivos 0600).

O arquivo registra a classificação `historical_unverified`. Conversas antigas são evidências do que foi dito, não comprovação automática de que aquilo era verdadeiro ou continua válido.

## Recuperação contextual

O Context Builder pode consultar até 80 sessões arquivadas e selecionar até três com correspondência lexical com os termos da tarefa. O conteúdo histórico é limitado a 5.000 caracteres no pacote.

A busca é lexical, não semântica. Ausência de resultados significa apenas que a busca não encontrou correspondência suficiente. Não significa que o projeto nunca discutiu o assunto.

O pacote informa:
- quantidade de sessões pesquisadas;
- sessões selecionadas;
- quantidade omitida;
- método de seleção;
- aviso de que o histórico não é conhecimento confirmado.

O registro de auditoria do pacote é salvo em `Contextos/Contextos_Enviados`, com a tarefa, objetivo, sessões selecionadas e omitidas. Handoffs existentes preservam o pacote gerado no momento da criação.

## Separação epistemológica

| Categoria | Significado |
|---|---|
| Histórico | O que foi dito ou aconteceu |
| Conhecimento confirmado | Informação validada por evidências |
| Hipótese | Explicação ainda não confirmada |
| Decisão atual | Escolha vigente |
| Decisão antiga | Escolha substituída ou abandonada |
| Pendência | Questão ainda aberta |

A estrutura cria os diretórios para essa organização, mas não classifica automaticamente conversas como conhecimento confirmado. Essa classificação exige evidências e um processo próprio de validação.

## Segurança e limites atuais

- A memória fica fora do workspace para não ser entregue automaticamente a agentes que só receberam acesso ao projeto.
- O endpoint de arquivamento é chamado pelo próprio frontend e grava somente no diretório externo derivado do workspace configurado.
- O Grifo limita tamanho, quantidade de mensagens e identificadores de sessão.
- O arquivo contém texto de conversas; não compartilhe a pasta sem revisar seu conteúdo.
- A busca atual usa palavras-chave e não entende sinônimos, relações implícitas ou validade temporal.
- A pasta `Contextos_Recuperados` está reservada para expansões futuras; a recuperação interativa sob demanda pela própria IA ainda precisa de integração com as ferramentas do runner.
- Os diretórios de conhecimento confirmado, hipóteses e decisões são uma estrutura inicial; ainda não existe workflow completo de aprovação/mudança de classificação.

## Princípio

O projeto guarda o que existe. O histórico guarda o que aconteceu. A memória organiza o que aprendemos. O Grifo decide o que recuperar e registra o que enviou e o que deixou de fora.
