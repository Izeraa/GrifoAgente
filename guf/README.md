# Modelos GGUF locais do Grifo Sentinela

Coloque aqui um arquivo de modelo com extensão `.gguf`. O Grifo procura primeiro nesta pasta e seleciona um arquivo GGUF automaticamente.

Para a configuração econômica inicial, use um modelo pequeno, por exemplo Qwen2.5-0.5B-Instruct quantizado em Q4_K_M. O modelo não é incluído no Git e deve ser obtido pelo usuário.

O Grifo inicia o runtime `llama-server` (do projeto llama.cpp) quando o botão **Ligar Sentinela Grifo** é acionado. Instale o llama.cpp e deixe o executável `llama-server` disponível no PATH. O servidor é limitado a 127.0.0.1:8080 e contexto 2048 nesta primeira integração.

Se houver mais de um GGUF, a primeira versão escolhe um arquivo automaticamente; mantenha apenas o modelo desejado nesta pasta. O Grifo não baixa modelos automaticamente.
