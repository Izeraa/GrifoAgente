# MuseCpp

MuseCpp é o projeto de runtime local de inferência do Grifo, nomeado em homenagem à Muse, que aceitou o trabalho maluco. 🦅

## Estado atual

<badge>Protótipo experimental</badge>

Neste snapshot, `guf/musecpp` contém um crate Rust independente com código experimental para leitura de estruturas GGUF, metadados, tensores e operações numéricas de redes Transformer.

O executável atual (`src/main.rs`) lê o cabeçalho GGUF e imprime a versão e as quantidades de tensores e metadados. A presença de funções experimentais em `src/lib.rs` não comprova que um modelo completo possa ser carregado ou que a geração de texto esteja funcional.

- Não está integrado à Sentinela.
- Não é ainda um runtime baseado no llama.cpp.
- Não faz parte do workspace Cargo raiz no estado documentado.
- Não há comprovação registrada de inferência real ponta a ponta.

## Direção arquitetural planejada

A direção discutida é aproveitar o motor do **llama.cpp**, gerenciado por uma camada Rust própria, em vez de reimplementar todos os kernels de inferência. A primeira abordagem proposta é iniciar e monitorar `llama-server` como processo separado e expor um contrato HTTP local compatível com OpenAI.

O llamafile continua sendo uma alternativa de runtime. MuseCpp não deve ser obrigatório para o Grifo, e a integração com a Sentinela será uma etapa separada, sujeita a autorização explícita.

Consulte [Plano arquitetural e validação do MuseCpp](../../docs/futuroproximo/MUSECPP-PLANO.md) para responsabilidades, arquitetura, testes, benchmarks, etapas e critérios de conclusão.

## Princípio de evolução

Uma etapa por vez, com evidência:

1. especificação e inventário;
2. gerenciador de processo isolado;
3. build reproduzível do llama.cpp;
4. inferência real com GGUF pequeno;
5. testes de contrato, falhas e recursos;
6. eventual integração autorizada com a Sentinela.

**Não declarar velocidade superior sem benchmark, nem funcionamento concluído sem build e inferência reais.**

Calculated madness: JS to design, Rust to stay.
