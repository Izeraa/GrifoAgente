# MuseCpp — plano arquitetural e validação

> **Estado do documento:** proposta arquitetural para o futuro próximo.
> **Estado do código no snapshot analisado:** protótipo Rust isolado em `guf/musecpp`; não integrado à Sentinela.
> **Última inspeção documental:** 14/12/2026.
> **Base analisada:** branch `main`, commit `a7e86c0bced4e37489ce88856462112930c35612`.

## 1. Objetivo

MuseCpp é o projeto de motor local de inferência do ecossistema Grifo. A direção discutida é aproveitar o motor do **llama.cpp**, em vez de tentar reimplementar integralmente em Rust todas as operações necessárias para executar modelos GGUF.

O objetivo prático é oferecer à Sentinela um runtime local pequeno de instalar, previsível, controlável e testável. MuseCpp deve encapsular e organizar a execução do motor; não deve ser confundido com um novo formato de modelo nem com uma implementação própria de todas as operações de inferência.

A proposta não estabelece que MuseCpp será automaticamente mais rápido que o llama.cpp original. Se usar o mesmo motor e as mesmas configurações, a velocidade dependerá do build, backend, modelo, quantização e hardware. Qualquer alegação de ganho exige benchmark reproduzível.

## 2. Estado observado no repositório

No commit analisado existem:

- `guf/musecpp/Cargo.toml`: crate Rust independente, sem dependências declaradas.
- `guf/musecpp/src/lib.rs`: protótipo de leitura GGUF, estruturas de tensores, operações numéricas e tentativa experimental de montar/inferir um modelo.
- `guf/musecpp/src/main.rs`: executável que lê o cabeçalho GGUF e imprime versão, quantidade de tensores e metadados.
- `guf/musecpp/README.md`: descreve uma escada de evolução de leitura GGUF até geração de texto.

O crate não aparece como membro do workspace raiz no `Cargo.toml` analisado. Portanto, o CI Rust da raiz não deve ser interpretado como validação automática do MuseCpp.

**Conclusão do estado atual:** há um protótipo próprio de interpretação GGUF em Rust. Isso não equivale a um runtime baseado no llama.cpp, não comprova inferência funcional e não representa integração com a Sentinela.

Esta documentação não altera nem remove o protótipo existente. A decisão de reutilizar o llama.cpp é uma direção arquitetural proposta para a próxima evolução; a migração do protótipo só deve ocorrer em uma tarefa autorizada e isolada.

## 3. Limites de responsabilidade

### MuseCpp

- localizar e validar a configuração do runtime;
- preparar argumentos de inicialização de forma tipada;
- iniciar e encerrar o processo do motor;
- acompanhar PID, porta, saída, erros e estado de prontidão;
- verificar se o servidor realmente responde antes de declarar inicialização concluída;
- expor um contrato de comunicação estável;
- permitir selecionar modelo, contexto, threads, camadas de GPU e porta;
- registrar versão do motor e configuração efetiva para auditoria.

### llama.cpp

- carregar o modelo GGUF;
- executar tokenização e inferência;
- gerenciar memória do modelo e KV cache;
- aplicar os kernels e backends disponíveis;
- fornecer o servidor HTTP quando essa modalidade for escolhida.

### Sentinela

- continuar responsável por observar missões, registrar eventos, preservar evidências e produzir propostas;
- consumir o runtime por uma interface documentada;
- não depender de detalhes internos do llama.cpp;
- continuar capaz de usar outro runtime compatível, como llamafile, sem tornar MuseCpp obrigatório.

A Sentinela não deve ser modificada ou integrada como parte desta especificação. A integração será uma etapa separada e dependerá de autorização explícita.

## 4. Arquitetura proposta

A primeira versão deve privilegiar composição e isolamento, não uma cópia integral do código-fonte do llama.cpp.

```text
Sentinela
   |
   | contrato HTTP local compatível com OpenAI
   v
MuseCpp — gerenciador/adaptador Rust
   |
   | inicia, monitora e encerra
   v
llama-server — build controlado do llama.cpp
   |
   v
Modelo GGUF

Alternativa:
Sentinela ---> servidor llamafile compatível ---> Modelo GGUF
```

### 4.1 Camadas

1. **Configuração:** modelo, host, porta, contexto, threads, GPU layers, limites de geração e caminho do executável.
2. **Descoberta e validação:** verificar arquivos, permissões, versão, argumentos suportados e disponibilidade da porta.
3. **Processo:** iniciar o servidor, capturar logs, detectar encerramento inesperado e executar shutdown controlado.
4. **Prontidão:** consultar um endpoint de health/modelos e só declarar o runtime pronto após resposta válida.
5. **Contrato HTTP:** manter a comunicação externa independente do processo interno, preferencialmente com endpoints compatíveis com OpenAI usados pela Sentinela.
6. **Diagnóstico:** expor versão, caminho do binário, modelo carregado, porta, estado, código de saída e resumo dos logs sem revelar segredos.

### 4.2 Processo separado

A primeira integração deve executar o llama-server como processo separado, gerenciado pelo MuseCpp. Isso reduz acoplamento com FFI e permite substituir o binário sem reconstruir o núcleo Rust.

Bindings nativos podem ser avaliados futuramente se houver benefício medido que justifique o custo de compilação, manutenção e depuração. Não são requisito da primeira etapa.

### 4.3 Build e backends

- Começar com build CPU mínimo e reproduzível.
- Manter aceleração por GPU como opção separada, nunca como requisito.
- Fixar uma versão ou commit upstream do llama.cpp; não acompanhar silenciosamente mudanças de `master`.
- Documentar flags CMake efetivamente usadas.
- Não incluir backends que não sejam usados ou testados no ambiente-alvo.
- Registrar licença, origem e versão do código upstream incorporado ou compilado.

A escolha entre submódulo Git, checkout controlado durante o build ou código vendorizado deve ser decidida antes da implementação. Não copiar o projeto inteiro sem necessidade nem depender de uma versão flutuante.

## 5. Contrato de comunicação

A fronteira pública preferencial é HTTP local, compatível com o formato OpenAI que a Sentinela já utiliza.

Requisitos:

- host padrão restrito a loopback;
- porta configurável, com verificação de conflito antes de iniciar;
- endpoint de health/prontidão;
- endpoint de identificação de modelos;
- endpoint de chat completions compatível com o consumidor;
- timeout de inicialização, requisição e encerramento;
- erros estruturados e logs suficientes para diagnóstico;
- nenhuma chave ou segredo gravado em logs;
- nenhum sucesso reportado antes da confirmação de prontidão.

A compatibilidade deve ser verificada por testes de contrato. Não presumir que todo servidor que usa o formato OpenAI implementa todos os campos ou parâmetros da mesma maneira.

## 6. Configuração e recursos

A configuração deve ser tipada e validada antes de iniciar o processo. No mínimo:

| Campo | Finalidade |
|---|---|
| `model_path` | Caminho do GGUF |
| `host` | Interface de escuta; padrão loopback |
| `port` | Porta HTTP configurável |
| `context_size` | Limite de contexto |
| `threads` | Threads de CPU |
| `gpu_layers` | Camadas transferidas para GPU, se suportado |
| `max_tokens` | Limite de saída |
| `temperature` / `top_p` | Parâmetros de amostragem |
| `runtime_path` | Caminho explícito do executável, quando necessário |

Valores padrão devem ser conservadores e não prometer desempenho. O hardware de referência inclui máquinas com pouca RAM e CPU de entrada; por isso, contexto, threads, batch e tamanho do modelo precisam ser configuráveis e documentados.

MuseCpp não deve baixar modelos automaticamente na primeira versão. O usuário escolhe e fornece o GGUF, respeitando licenças e espaço disponível.

## 7. Estratégia de testes — não depender de um único ambiente

A limitação de não conseguir compilar ou executar o llama.cpp completo em todo ambiente de desenvolvimento deve ser tratada pelo desenho dos testes, não escondida.

### Nível A — testes Rust sem motor real

Executáveis em CI comum:

- validação de configuração e argumentos;
- normalização e validação de caminhos;
- detecção de porta ocupada;
- montagem dos comandos sem executá-los;
- parser de logs e estados de processo;
- timeouts e transições de estado;
- cliente HTTP contra servidor mock;
- compatibilidade do contrato de requisição/resposta;
- tratamento de falhas e encerramento.

Esses testes validam o gerenciador e o contrato, não a inferência.

### Nível B — build do motor

Em runner Linux dedicado ou job opcional:

- obter a versão upstream fixada;
- configurar CMake com CPU mínimo;
- compilar `llama-server`;
- registrar versão, flags e artefatos;
- verificar que o executável inicia e responde ao health check.

A falha ou indisponibilidade desse job deve ser reportada separadamente dos testes unitários Rust.

### Nível C — inferência real

Em ambiente com recursos e modelo disponíveis:

- carregar um GGUF pequeno e conhecido;
- enviar prompt determinístico;
- confirmar resposta não vazia e encerramento correto;
- registrar versão do motor, hash do modelo, configuração, latência, tokens/s e pico de RAM;
- repetir o teste para detectar regressões.

A resposta textual não precisa ser idêntica entre execuções; os critérios devem validar estrutura, conclusão e limites, não uma frase exata.

### Nível D — integração com Sentinela

Somente após autorização e implementação separada:

- executar uma missão observada usando MuseCpp;
- confirmar comunicação HTTP real;
- verificar registro dos eventos e propostas;
- simular indisponibilidade, timeout e queda do processo;
- confirmar que os dados da missão permanecem preservados;
- testar também um runtime alternativo para provar que MuseCpp não é obrigatório.

## 8. Benchmark e alegações de desempenho

Não declarar MuseCpp mais rápido sem comparação experimental.

Comparar, no mesmo hardware, modelo, quantização, contexto e parâmetros:

- tempo de inicialização e carregamento;
- latência até o primeiro token;
- tokens por segundo durante geração;
- pico de RAM;
- uso de CPU;
- tamanho do executável e dependências;
- tempo e custo de build.

Comparações entre MuseCpp e llama.cpp que usam o mesmo binário/motor podem demonstrar apenas o custo do adaptador e do gerenciamento, não uma melhoria intrínseca na inferência.

## 9. Etapas propostas

### Etapa 0 — especificação e inventário

- [x] registrar a direção arquitetural e a separação de responsabilidades;
- [x] registrar o estado real do protótipo atual;
- [x] definir testes em camadas e critérios para alegações de desempenho;
- [ ] decidir estratégia de obtenção e fixação do llama.cpp.

### Etapa 1 — gerenciador de processo isolado

- [ ] criar configuração tipada e validação;
- [ ] detectar executável, modelo e porta;
- [ ] iniciar e encerrar processo de teste controlado;
- [ ] capturar logs e estados;
- [ ] implementar health check e timeout;
- [ ] criar testes unitários e mocks HTTP.

### Etapa 2 — runtime llama.cpp

- [ ] compilar versão upstream fixada com CPU mínimo;
- [ ] iniciar `llama-server` por meio do gerenciador;
- [ ] validar endpoints e parâmetros suportados;
- [ ] executar inferência real com GGUF pequeno;
- [ ] documentar consumo e limitações.

### Etapa 3 — robustez e alternativas

- [ ] adicionar detecção de encerramento inesperado e recuperação segura;
- [ ] testar portas alternativas e conflito de processos;
- [ ] documentar uso de llamafile como runtime alternativo;
- [ ] comparar desempenho com metodologia reproduzível.

### Etapa 4 — integração autorizada

- [ ] propor contrato de integração à Sentinela;
- [ ] obter autorização antes de alterar módulos existentes;
- [ ] implementar adaptador sem acoplar a Sentinela ao llama.cpp;
- [ ] executar testes ponta a ponta e registrar evidências.

## 10. Critérios de conclusão

MuseCpp só poderá ser descrito como runtime baseado no llama.cpp quando:

1. a versão upstream e o método de build estiverem fixados e documentados;
2. o gerenciador iniciar o servidor e confirmar sua prontidão;
3. uma inferência real com GGUF tiver sido executada com evidência;
4. os testes de contrato e de falha estiverem registrados;
5. os limites de hardware e configuração estiverem documentados.

A integração com Sentinela é um critério separado. Não declarar integração concluída apenas porque o servidor responde isoladamente.

## 11. Não objetivos desta etapa

- reimplementar todos os kernels do llama.cpp em Rust;
- substituir imediatamente o protótipo atual;
- alterar `src/sentinel.rs` ou a interface da Sentinela;
- tornar MuseCpp dependência obrigatória do Grifo;
- baixar modelos automaticamente;
- prometer aceleração sem benchmark;
- afirmar suporte a qualquer arquitetura GGUF sem teste.

## 12. Princípio orientador

MuseCpp deve ser pequeno na responsabilidade, não necessariamente na quantidade de código upstream utilizada. Seu valor está em tornar o motor fácil de configurar, iniciar, monitorar, testar, substituir e auditar.

**O Grifo não precisa do motor mais famoso nem de um motor próprio a qualquer custo. Precisa de um runtime eficiente, confiável e substituível.**
