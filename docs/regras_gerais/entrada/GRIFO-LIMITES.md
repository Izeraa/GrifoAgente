# Limites

| Limite | Valor | Onde |
|---|---|---|
| Contexto informado ao Yoagent | 8192 tokens | `intelligence/single.rs` `CONTEXT_TOKENS` |
| Tokens máximos de resposta (chat) | 1024 | `intelligence/single.rs` `MAX_OUTPUT_TOKENS` |
| Rodadas de ferramentas | 6 | `intelligence/single.rs` `MAX_TOOL_ROUNDS` |
| Saída de ferramenta | 6000 caracteres | `intelligence/single.rs` `MAX_TOOL_CHARS` |
| Timeout sem evento (chat) | 120 s | `intelligence/single.rs` `IDLE_TIMEOUT_SECS` |
| Leitura/gravação pelas rotas `/api/fs/*` e análise | 200 000 bytes | `server.rs` `MAX_READ_BYTES` |
| Histórico lido | 60 mensagens | `database.rs` |
| Chamada do `intelligence/llm.rs` | timeout 300 s | `intelligence/llm.rs` |

O limite de 200 000 bytes é da **rota HTTP**; não é o limite interno das ferramentas de leitura do Yoagent (testar separadamente).

## Análise de arquivos pela IA (`/analyze`)
- O arquivo é dividido em partes que cabem no contexto. Começa supondo **4096 tokens**; se o servidor devolver erro de contexto, lê o tamanho real da mensagem e refaz.
- Reserva `contexto/4` tokens (entre 128 e 1200) para a resposta e 300 de prompt; usa ≈2,5 caracteres por token.
- No máximo **10 partes** por arquivo (o resto não é analisado; a tela avisa).

## Árvore
Varredura: 2000 itens; ignora `target`, `.git`, `__pycache__`, `node_modules`; não segue links simbólicos. Nome de subprojeto: até 40 caracteres (letras, números, espaço, `-`, `_`). Prompt `SendSqlite`: mapa cortado em 30 000 caracteres, objetivo em 4000, até 20 subprojetos e 5 níveis. Funções por arquivo: até 300 linhas gravadas / 200 vindas da IA.

## Atenção
`CONTEXT_TOKENS = 8192` não confere com o contexto real do servidor: um Llamafile iniciado com `-c 1024` falha no chat. Inicie o servidor com contexto compatível (ex.: `-c 8192`) ou ajuste a constante. O PC alvo tem 4 GB de RAM: não aumente limites às cegas.

## Ações destrutivas
`/aplicar` pede confirmação e cria `.bak`; excluir subprojeto pede confirmação. **Não há** política geral de confirmação para comandos nem execução de terminal (a ferramenta `bash` não é oferecida).
