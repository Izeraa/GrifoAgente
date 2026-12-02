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

Ajustes no código (src/runner.rs):
  CONTEXT_TOKENS    = tamanho de contexto do Llamafile (-c)
  MAX_OUTPUT_TOKENS = limite de tokens por resposta
