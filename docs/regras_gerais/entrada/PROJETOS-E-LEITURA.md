# Projetos e leitura de conhecimento

O Gerenciador de Projetos é uma interface complementar à Árvore. Ele não move nem reorganiza os arquivos físicos e não substitui as relações da Árvore.

## Conceitos

- **Pasta:** diretório real no disco.
- **Projeto:** uma pasta escolhida pelo usuário dentro da pasta de trabalho autorizada.
- **Árvore:** representação relacional/hierárquica construída pela ferramenta Árvore.
- **Gerenciador:** navegação por colunas, leitura de arquivos e consulta dos índices do Projeto.

## Banco especializado

Os dados ficam em `GrifoAgente/projects.sqlite3`, separado do banco principal. Tabelas:

- `projects`: nome, raiz canônica, data da leitura e contagens.
- `project_files`: caminho relativo, extensão, tamanho, linhas, SHA-256 e conteúdo textual compatível.
- `project_symbols`: declarações reconhecidas, arquivo, tipo, linha e assinatura.

Índices SQLite cobrem caminho de arquivo, nome de símbolo e arquivo do símbolo.

## Leitura e limites da primeira versão

- Um Projeto representa uma única pasta dentro da pasta de trabalho autorizada.
- Até 3.000 arquivos e profundidade 16.
- Conteúdo textual até 256 KiB por arquivo e 20 MiB no total.
- Ignora links simbólicos, diretórios ocultos, `.git`, `target`, `node_modules`, `vendor`, `.cache`, `dist`, `build` e a pasta `GrifoAgente`.
- Ignora nomes comuns de credenciais e chaves privadas (`id_rsa`, `id_ed25519`, `credentials.json`, `secrets.json`) e extensões `.pem`, `.key`, `.p12`, `.pfx`.
- Binários e arquivos fora dos limites mantêm metadados, mas não conteúdo textual.
- A atualização atual refaz o inventário e os índices dentro de uma transação SQLite; não é ainda uma atualização incremental por hash.
- O indexador lexical inicial reconhece declarações comuns em Rust, Python, JavaScript/TypeScript, Kotlin/Java, Go e C/C++. Não é um parser semântico e não resolve todas as chamadas, imports, macros, traits ou dispatch dinâmico.
- O botão de envio à IA inclui o conteúdo do arquivo selecionado e os símbolos reconhecidos, com limite de contexto na interface. Não envia automaticamente todo o Projeto ao modelo.

## API

- `GET /api/projects`
- `POST /api/projects` com `{ "name": "...", "path": "subpasta" }`; path vazio usa a raiz autorizada.
- `GET /api/projects/{id}`
- `POST /api/projects/{id}/refresh`
- `GET /api/projects/{id}/files?directory=...`
- `GET /api/projects/{id}/file?path=...`
- `GET /api/projects/{id}/symbols?path=...`

Todas as raízes são canonicalizadas e precisam permanecer dentro da pasta de trabalho autorizada. A leitura é somente leitura.

## Próximas evoluções possíveis

- Projetos compostos por múltiplas raízes físicas.
- Atualização incremental real por hash, sem reindexar arquivos inalterados.
- Índice textual completo e busca semântica/lexical sob demanda.
- Parseres específicos por linguagem e relações entre símbolos.
- Recuperação de contexto do SQLite diretamente como ferramenta do agente, com limites de tokens.
