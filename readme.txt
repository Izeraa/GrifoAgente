(Este arquivo é o resumo antigo. A documentação atual está em README.md e docs/.)

Grifo Agente

Página:    http://127.0.0.1:3000
Llamafile: http://192.168.0.134:8080/v1   (IP do celular, termina em /v1)

Menu de controle:  ./cargo.sh
  [1] Iniciar servidor (segundo plano, log em grifo.log)
  [2] Fechar servidor
  [3] cargo build
  [4] cargo run (primeiro plano)
Também funciona direto: ./cargo.sh 1

Ferramentas do Yoagent (list_files, read_file, search, write_file, edit_file)
  - Ficam presas na pasta autorizada (PathSandbox).
  - O bash do Yoagent NÃO é usado.
  - Escrever/editar só funciona se ativado em Configurações.
  - O modelo pede a ferramenta escrevendo um JSON no texto; o Rust executa e
    devolve o resultado. Não precisa de --jinja nem de nada especial no
    Llamafile do celular.

Ajustes no código (src/intelligence/single.rs):
  CONTEXT_TOKENS    = tamanho de contexto do Llamafile (-c)
  MAX_OUTPUT_TOKENS = limite de tokens por resposta

Estrutura da pasta web/
  web/index.html          portal (escolha do modo)
  web/shared/             código comum aos dois modos (shared.js)
  web/grifo/              Modo Grifo — SEU código: chat, árvore (arvore.*), funções especiais
  web/yoagent/            Modo Yoagent — interface do agente de ferramentas (yoagent é de terceiros)
  web/_antigos/           arquivos antigos guardados

Árvore (http://127.0.0.1:3000/grifo/arvore.html)
  - Editor visual de hierarquia. Cada subprojeto = 1 arquivo .sqlite em ./trees/
    (as abas de baixo; duplo clique renomeia, × exclui, + cria).
  - Tabelas por arquivo: tree_nodes, tree_arrows, tree_functions, tree_meta.
  - "Varrer pasta" importa a estrutura da pasta autorizada (ignora target/.git/
    __pycache__/node_modules) com layout automático.
  - API: GET/POST /api/trees · GET/PUT/DELETE /api/trees/{nome}
         POST /api/trees/{nome}/scan?path=  · POST /api/trees/{nome}/rename
    Os comandos /arvore, /ver-arvore e /ver-funcoes usam o subprojeto "principal"
    (ou ?tree=nome).

Fonte do modelo (Configurações): Llamafile, Ollama ou Modelo remoto (API Key)
  - Os três usam o protocolo OpenAI (/v1/chat/completions).
  - Ollama:  http://localhost:11434/v1 + nome do modelo (ex.: llama3.2)
  - Remoto:  https://... (OpenAI, OpenRouter, Groq...) + API Key + modelo
  - A API Key fica só no grifo-config.json (já está no .gitignore) e nunca volta ao navegador.

Yoagent — expor um arquivo para a IA analisar e mudar
  /editar <arquivo> | <o que mudar>   envia o arquivo; a IA responde com o arquivo completo modificado
  /aplicar                            grava (pede confirmação, mostra +/− linhas, cria <arquivo>.bak)
  Precisa de "criar e editar arquivos" ligado em /config.

Grifo — numeração § (Indice1..5 de cada item da árvore)
  § 001 : 📄 build.rs
  § 002.0 : 📁 Creator/            (pasta termina em .0)
  § 002.1.0 : 📁 Creator/GLTF/
  § 002.1.1 : 📄 Creator/GLTF/Cargo.toml
  § 002.1.2.0 : 📁 Creator/GLTF/src/
  § 002.1.2.1 : 📄 Creator/GLTF/src/lib.rs
  Indice1 = projeto (página 1); Indice2.. continuam em subprojetos (outro .sqlite = outra página).
  Editor: "Numerar §" (pelas setas "contém"), "Subprojeto ⤵" (abre/cria o .sqlite da pasta),
  "↑ Pai", "Manifesto". Comandos: /manifesto [subprojeto], /editar-arvore.
  /planejar já envia o manifesto do subprojeto "principal" ao modelo como contexto.

Árvore — linha de cada item no .sqlite (vira o prompt da IA)
  [local] [nome do arquivo] [em andamento | concluído] [% concluído] [funções] [indice1..indice5]
  - Layer Text do desenho = funções do arquivo, uma por linha:  assinatura — resumo
    (linha começando com ✗ = função que ainda falta implementar)
  - Painel à direita: Local, Nome, Estado, % e o botão "Analisar funções com a IA".
    A IA recebe o arquivo (local + nome) e devolve só as DECLARAÇÕES; o servidor grava em
    tree_functions e preenche a layer Text.
  - Só é preciso UMA fonte de modelo funcionando (Llamafile OU Ollama OU remoto).
  - Níveis: Indice1 projeto · 2 subprojeto · 3 sub do subprojeto · 4 · 5
  - /manifesto [subprojeto] mostra o prompt-base:  § código : local/arquivo | estado | % | [funções]

Fontes de modelo (Configurações): Llamafile · Ollama · ChatGPT (OpenAI) · Claude (Anthropic)
  · DeepSeek · NVIDIA NIM · Outro remoto. Todas via protocolo OpenAI (/chat/completions).
  Endereços padrão: openai https://api.openai.com/v1 · anthropic https://api.anthropic.com/v1
  deepseek https://api.deepseek.com · nvidia https://integrate.api.nvidia.com/v1
  Use "Testar conexão" para listar os nomes de modelo válidos da sua conta.

SendSqlite(file_name) — manda uma árvore (.sqlite) para a IA
  JS:      SendSqlite("Creator", "adicionar suporte a FBX")  -> texto do prompt
  Chat:    /enviar-arvore [subprojeto] | <objetivo>   (sem "|" usa a árvore "principal")
  Editor:  botão "📨 Enviar à IA" (leva o prompt pronto para o chat do Modo Grifo)
  API:     GET /api/trees/{nome}/prompt?goal=...&sub=1   (sub=0 = sem os subprojetos)
  O texto do prompt fica nas constantes PROMPT_* em src/system/tree.rs.

Estrutura .txt (editor da árvore → botão "Estrutura .txt")
  - Cole ou carregue uma árvore em texto (├── └── │, ícones 📁📄 e "← descrição") e clique em "Criar na árvore":
    cria os nós, as setas "contém", a numeração § e as descrições (coluna note no .sqlite).
  - "Gerar .txt desta página" faz o caminho inverso; "Baixar .txt" salva o arquivo.
  - Linhas sem ├──/└── são tratadas como continuação da descrição do item anterior.
  - A pasta raiz do texto vira § 000.0 (o próprio projeto); os filhos começam em § 001.

