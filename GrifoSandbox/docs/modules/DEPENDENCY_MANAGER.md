# Dependency Manager

**Estado:** implementação parcial em C11; catálogo SQLite, scanner ELF, sondagem de presença, resolução direta e construção inicial de árvore transitiva ELF adicionados. A árvore é limitada e não representa ainda a resolução real completa do dynamic loader. ABI, versões de símbolos, cache/ordem do loader, provedores, autorização de alterações no host e gate do Core ainda não implementados.

**Plataforma de referência inicial:** Linux x86_64 (64 bits).

## 1. Objetivo

O Dependency Manager identifica, cataloga, verifica e coordena a resolução das dependências necessárias para que programas e ferramentas possam ser executados em um ambiente do Grifo Sandbox.

Uma dependência pode pertencer a uma distribuição gerenciada, a um programa independente ou ao sistema hospedeiro. O módulo não deve presumir que todo programa pertence a Rust, Python, GCC ou a qualquer outra distribuição do Sandbox.

O Dependency Manager é determinístico. Não é agente de IA, executor de processos, instalador genérico nem substituto dos gerenciadores de pacotes do sistema.

## 2. Princípios obrigatórios

1. **Modelo híbrido:** combinar requisitos declarados com descoberta técnica.
2. **Rastreabilidade:** registrar origem, método, resultado e evidência de cada verificação.
3. **Separação de ambientes:** distinguir dependências internas, do sistema hospedeiro e opcionais.
4. **Compatibilidade explícita:** considerar arquitetura, ABI, loader, libc, versões, símbolos e requisitos de kernel quando aplicável.
5. **Falha fechada:** requisito obrigatório ausente, incompatível ou desconhecido impede a execução normal.
6. **Sem instalação silenciosa:** nenhuma alteração no sistema hospedeiro sem autorização explícita.
7. **Sem falsa certeza:** ausência de evidência não significa compatibilidade.
8. **Independência de distribuição:** o núcleo não pode depender exclusivamente de APT, Ubuntu ou de um gerenciador de pacotes específico.
9. **Não interferência:** resolver dependências não pode remover ou substituir arquivos de projetos do usuário.
10. **Auditoria:** verificações e resoluções relevantes devem deixar histórico.

## 3. Fontes de requisitos: modelo híbrido

O módulo combina duas fontes complementares.

### 3.1 Declaração

O programa, pacote, distribuição ou cliente pode declarar requisitos por meio de metadados ou de uma estrutura fornecida ao Core.

A declaração deve identificar, quando conhecido: nome e identidade do requisito; versão ou intervalo; categoria e escopo; obrigatoriedade; arquitetura e plataforma; condição ou recurso exigido; origem da declaração.

Declarações são requisitos informados, não prova de que a dependência está instalada ou funcional.

### 3.2 Descoberta

O Dependency Scanner examina os artefatos e o contexto autorizado para encontrar requisitos adicionais.

Métodos possíveis, conforme o tipo de artefato:

- Inspeção de cabeçalhos e metadados ELF.
- Identificação do interpretador ELF por meio de PT_INTERP.
- Leitura de entradas DT_NEEDED e metadados de versão de símbolos.
- Inspeção de metadados de pacotes.
- Leitura de manifestos e arquivos de configuração.
- Verificações específicas de recursos do kernel, dispositivos, interfaces e permissões.
- Consultas aos provedores de dependências disponíveis.

A descoberta deve ser não destrutiva. Não executar binários desconhecidos apenas para descobrir dependências. Ferramentas externas de inspeção devem ser invocadas de forma controlada e seus resultados tratados como dados não confiáveis.

A inspeção de ELF não identifica todas as dependências possíveis: carregamento dinâmico por dlopen, plugins, módulos opcionais, recursos acessados em runtime e dependências condicionais podem exigir declaração ou testes específicos.

### 3.3 Conciliação

O módulo compara declarações com descobertas e mantém todas as evidências.

Divergências devem ser registradas, não apagadas. Uma dependência descoberta e não declarada pode indicar metadados incompletos; uma dependência declarada e não encontrada na inspeção pode ser carregada dinamicamente ou ser condicional.

## 4. Origem e confiança das evidências

Cada evidência deve registrar fonte, método e versão do método, artefato ou contexto examinado, instante da verificação, resultado normalizado, nível de confiança e limitações conhecidas.

Estados de evidência:

- **DECLARED:** requisito informado por uma fonte declarativa.
- **CONFIRMED:** verificado por método apropriado.
- **INFERRED:** deduzido de indícios, sem confirmação suficiente.
- **UNVERIFIED:** ainda não verificado.
- **CONTRADICTED:** evidência em conflito com outra informação.

Esses estados qualificam evidências, não substituem o estado final da verificação.

## 5. Categorias e escopos

### 5.1 Categorias

- **INTERNAL:** arquivos fornecidos dentro de uma distribuição ou ambiente gerenciado, como bibliotecas, runtimes e ferramentas auxiliares.
- **HOST:** recursos e componentes fornecidos pelo sistema hospedeiro, como bibliotecas de integração, FUSE, interfaces de dispositivos ou recursos do kernel.
- **OPTIONAL:** requisito necessário apenas para uma funcionalidade específica ou caminho opcional.

Uma dependência opcional ausente não bloqueia funcionalidades que não a utilizam. O requisito deve estar associado à capacidade ou funcionalidade que o exige.

### 5.2 Escopo

O catálogo deve distinguir pelo menos:

- DISTRIBUTION: requisito de uma distribuição gerenciada.
- PROGRAM: requisito de um programa específico.
- ENVIRONMENT: requisito do ambiente de execução.
- HOST: requisito do sistema hospedeiro.
- FEATURE: requisito de uma funcionalidade opcional.

Uma dependência pode ser compartilhada por vários consumidores. O registro não deve duplicar sua identidade apenas porque vários programas a utilizam.

## 6. Componentes lógicos

Os nomes abaixo representam responsabilidades internas. Não exigem cinco executáveis ou cinco bibliotecas independentes.

### Dependency Scanner

Descobre requisitos a partir de artefatos e contextos permitidos. Não instala nem altera dependências.

### Dependency Catalog

Mantém identidades, versões, requisitos, fontes, evidências e relações no SQLite.

### Compatibility Checker

Avalia arquitetura, ABI, loader, libc, bibliotecas, versões, símbolos, recursos de kernel e condições de acesso pertinentes.

### Dependency Resolver

Analisa requisitos não atendidos e identifica opções de resolução. Não presume que pode aplicar qualquer alteração.

### Dependency Validator

Executa novamente verificações relevantes após uma resolução e registra o resultado. Uma ação solicitada não é considerada bem-sucedida até que a condição seja verificada.

## 7. Provedores de resolução

O Dependency Resolver poderá consultar provedores especializados. Um provedor encapsula as particularidades de um mecanismo de obtenção ou configuração, sem transferir a ele a autoridade sobre as políticas do Sandbox.

Tipos previstos:

- **Internal Provider:** resolve dependências fornecidas por ambientes e distribuições gerenciados pelo Sandbox.
- **Host Package Provider:** consulta gerenciadores de pacotes do sistema hospedeiro, como APT, DNF ou outros, conforme disponibilidade.
- **System Feature Provider:** verifica recursos do kernel, interfaces, dispositivos, permissões e serviços do sistema.
- **Manual Provider:** apresenta instruções quando não existe resolução automática segura ou suportada.

O núcleo do Dependency Manager deve usar uma interface comum de provedor e não invocar comandos específicos de uma distribuição diretamente em toda a sua lógica.

A existência de um provedor não significa que ele esteja implementado ou habilitado.

### 7.1 Política de autorização

- Consultar e verificar disponibilidade pode ocorrer sem modificar o host.
- Instalar, remover, atualizar, habilitar serviços ou alterar configurações do host exige autorização explícita.
- A autorização deve identificar a ação, o alvo e os efeitos previstos.
- O módulo não deve elevar privilégios por conta própria.
- Se a ação exigir privilégios administrativos, deve solicitar que o usuário a execute por um mecanismo apropriado ou autorize um fluxo explícito e limitado.
- Nenhum provedor pode executar comandos construídos a partir de dados não confiáveis sem validação rigorosa e política de execução controlada.
- O resultado deve distinguir ação sugerida, autorizada, tentada e verificada.

## 8. Compatibilidade e dependências do sistema

Uma dependência do sistema não é considerada satisfeita apenas porque um pacote com nome semelhante aparece como instalado.

As verificações devem ser específicas ao requisito. Conforme o caso, podem incluir presença e versão do pacote; existência e identidade de bibliotecas; arquitetura e ABI; disponibilidade do loader dinâmico; recursos e versão do kernel; presença de dispositivos ou interfaces; permissões efetivas do processo; montagem, serviço ou configuração necessários; possibilidade real de acesso a partir do contexto de execução.

O resultado precisa indicar o que foi verificado e o que permaneceu desconhecido.

### 8.1 Exemplo: AppImage e FUSE

O requisito de FUSE deve ser tratado como integração com o sistema hospedeiro, não como uma biblioteca arbitrária que pode ser copiada para qualquer distribuição interna.

A verificação deve distinguir, conforme a versão e o formato do AppImage:

- Qual interface ou versão de FUSE é exigida.
- Se os componentes compatíveis estão disponíveis.
- Se o dispositivo ou interface necessária existe e pode ser acessado.
- Se as permissões e a configuração do host permitem a operação.
- Se há alternativa suportada, como extrair o AppImage quando aplicável.

FUSE 2 e FUSE 3 não devem ser tratados automaticamente como intercambiáveis. A solução depende do AppImage, da versão do sistema e da integração disponível. O Dependency Manager deve identificar o requisito concreto antes de recomendar uma alteração.

## 8.2 Compatibility Checker inicial (implementação parcial)

A API `gs_dependency_check_host()` consulta os requisitos obrigatórios da categoria HOST previamente registrados para um consumidor e grava uma verificação e seus itens no catálogo.

Comportamento atual:

- Caminhos absolutos, incluindo o caminho declarado por PT_INTERP, são verificados exatamente com `stat()` e precisam apontar para arquivo regular.
- SONAMEs são procurados somente em diretórios convencionais x86_64: `/lib/x86_64-linux-gnu`, `/usr/lib/x86_64-linux-gnu`, `/lib64`, `/usr/lib64`, `/lib`, `/usr/lib` e `/usr/local/lib`.
- O resultado informa quantidade verificada, encontrada, ausente em caminho absoluto e não resolvida.
- A verificação é somente leitura: não executa binários, não carrega bibliotecas e não altera o host.
- Um caminho absoluto obrigatório ausente produz MISSING.
- SONAME não encontrado nos diretórios limitados produz UNKNOWN, não MISSING.
- Mesmo quando todos os arquivos são encontrados, o resultado permanece UNKNOWN.

**Limitações deliberadas:** esta etapa não reproduz a ordem de busca do dynamic loader, não consulta `ld.so.cache`, RPATH/RUNPATH ou `LD_LIBRARY_PATH`, não resolve dependências transitivas, não verifica versões de símbolos, libc ou ABI e não prova que o processo conseguirá carregar as bibliotecas no contexto real. Por isso, nunca emite READY. O resultado não pode liberar execução.

A API verifica apenas requisitos HOST obrigatórios do consumidor informado. Requisitos INTERNAL, opcionais e recursos como FUSE ainda exigem verificadores/provedores próprios.

## 8.3 Library Resolver inicial (implementação parcial)

A API `gs_dependency_resolve_libraries()` resolve candidatos para requisitos obrigatórios HOST cujo nome é um SONAME (não caminho absoluto).

Comportamento atual:

- Pesquisa primeiro em diretórios x86_64 convencionais, incluindo diretórios multiarch e locais.
- Aceita diretórios absolutos adicionais fornecidos explicitamente pelo chamador, com limite de 128 entradas.
- Não usa shell, não executa o programa analisado, não carrega bibliotecas e não altera o host.
- Um candidato precisa ser arquivo regular e apresentar cabeçalho ELF64, little-endian, máquina x86_64 e tipo ET_DYN.
- Cada resultado é registrado em `dependency_check_items`, com o caminho encontrado ou a razão de não resolução.
- Candidatos encontrados são classificados como RESOLVED; arquivos de nome correspondente com formato/arquitetura/tipo ELF incompatível são classificados como INCOMPATIBLE; ausência nos caminhos sondados permanece UNKNOWN.

**Limitações deliberadas:** a busca ainda não lê `/etc/ld.so.cache`, não reproduz a ordem de busca do dynamic loader, não interpreta RPATH/RUNPATH ou `LD_LIBRARY_PATH`, não consulta hwcaps, não verifica versões de símbolos nem ABI e não resolve dependências transitivas. O resultado geral permanece UNKNOWN mesmo quando todos os SONAMEs diretos são encontrados. Um arquivo ELF x86_64 ET_DYN com nome correspondente não é prova suficiente de compatibilidade.

Os diretórios extras são dados de busca explícitos e precisam vir de uma fonte confiável do chamador. Caminhos relativos são recusados para evitar dependência acidental do diretório de trabalho. Esta API não é um gate de execução.

## 8.4 Dependency Tree inicial (implementação parcial)

A API `gs_dependency_build_tree()` percorre recursivamente as entradas `DT_NEEDED` encontradas em um artefato raiz e nos candidatos de bibliotecas compartilhadas resolvidos.

O catálogo recebe três estruturas:

- `dependency_graphs`: execução da análise, consumidor, artefato raiz e estado geral.
- `dependency_graph_nodes`: raiz e arquivos ELF encontrados, com caminho, SONAME, profundidade e estado da inspeção.
- `dependency_graph_edges`: relação entre o arquivo que solicita uma dependência e o SONAME solicitado, incluindo estado, destino quando encontrado e detalhe diagnóstico.

Estados de aresta incluem `RESOLVED`, `SHARED`, `CYCLE`, `UNKNOWN`, `INCOMPATIBLE` e `LIMIT_REACHED`. Bibliotecas compartilhadas são representadas por um único nó por caminho dentro de cada grafo. Ciclos na pilha ativa são identificados sem recursão infinita.

Limites de segurança e recursos da primeira versão:

- Linux ELF64 little-endian x86_64; candidatos precisam ser arquivos regulares ET_DYN.
- Busca nos diretórios x86_64 convencionais e nos diretórios absolutos extras fornecidos pelo chamador.
- Limite de 4096 nós e profundidade de 64 níveis.
- A análise lê metadados; não executa nem carrega binários e não altera o host.
- Cada grafo tem identificador persistente e contagens consultáveis após a construção.
- Resultados permanecem UNKNOWN mesmo quando todas as arestas diretas são resolvidas.

Limitações: a árvore segue apenas `DT_NEEDED`; nomes contendo barra, expansão de tokens do loader, `ld.so.cache`, RPATH/RUNPATH, `LD_LIBRARY_PATH`, hwcaps, dependências condicionais, `dlopen`, plugins, ABI e versões de símbolos ainda não são resolvidos. A árvore é um mapa de evidências e candidatos, não uma garantia de que o programa carregará corretamente.

## 9. Contrato com o Core

O Core coordena o fluxo. O Dependency Manager recebe um pedido de verificação e devolve um relatório estruturado. O módulo não executa o programa.

### 9.1 Dados de entrada conceituais

- program_id: identificador estável do programa, quando disponível;
- program_path: caminho do artefato;
- environment_id: identificador do ambiente, opcional;
- architecture: arquitetura esperada;
- platform: plataforma de destino;
- requirements: requisitos declarados;
- execution_context: informações relevantes sobre o contexto pretendido;
- requested_features: funcionalidades que serão utilizadas.

Os caminhos devem ser validados e interpretados dentro das fronteiras de filesystem definidas pelo Sandbox. O módulo não deve confiar em caminhos fornecidos sem validação.

### 9.2 Estados finais

- **READY:** todos os requisitos obrigatórios relevantes foram verificados como atendidos.
- **MISSING:** um ou mais requisitos obrigatórios estão ausentes.
- **INCOMPATIBLE:** existe incompatibilidade confirmada.
- **NEEDS_ACTION:** é necessária uma ação ou autorização antes de prosseguir.
- **UNKNOWN:** não foi possível verificar suficientemente um ou mais requisitos obrigatórios.

READY só pode ser emitido quando todos os requisitos obrigatórios do escopo solicitado estiverem satisfeitos. Requisitos opcionais não utilizados não bloqueiam o resultado.

### 9.3 Relatório

O resultado deve conter estado final; requisitos avaliados; estado individual de cada requisito; evidências e respectivas origens; incompatibilidades; requisitos ausentes ou desconhecidos; ações sugeridas; ações que exigem autorização; identificador e instante da verificação.

UNKNOWN nunca pode ser convertido em READY por ausência de erro.

### 9.4 Gate de execução

O Core só libera a solicitação ao Process Manager quando o relatório estiver READY para o conjunto de funcionalidades solicitado.

MISSING, INCOMPATIBLE, NEEDS_ACTION e UNKNOWN bloqueiam a execução normal. Um fluxo futuro de exceção, se existir, deverá ser explícito, autorizado, restrito e auditado; não faz parte deste contrato inicial.

O Process Manager continua responsável por executar processos. O Dependency Manager não chama exec para iniciar o programa do cliente.

## 10. Relação com os demais módulos

### Core

Solicita verificações, recebe relatórios e aplica o gate antes de solicitar execução.

### Distribution Manager

Fornece identificadores, versões, arquitetura e caminhos dos ambientes gerenciados. O Dependency Manager verifica os requisitos desses ambientes, mas não administra backups nem restaura distribuições.

O vínculo entre bancos deve usar identificadores estáveis documentados. Não presumir que dois bancos SQLite independentes compartilham transações.

### Filesystem Manager

Prepara e monta os caminhos do ambiente de execução. O Dependency Manager verifica requisitos e compatibilidade; não cria rootfs, não aplica mounts e não substitui as validações de caminho do Filesystem Manager.

### Process Manager

Executa somente depois da decisão do Core. O Dependency Manager não cria processos de workload nem gerencia stdout, stderr, timeout ou encerramento.

### Security Manager

Continua responsável pelas políticas de segurança de processos. A verificação de dependências não substitui namespaces, capabilities, seccomp, controle de descritores ou isolamento do filesystem.

## 11. Banco SQLite

Banco proposto: Database/dependencies.sqlite.

O SQLite armazena metadados, relações, evidências e histórico. Os arquivos reais das dependências permanecem no filesystem ou são fornecidos pelo sistema hospedeiro.

### 11.1 Modelo lógico inicial

- dependencies: identidade canônica da dependência e categoria.
- dependency_versions: versões, plataforma, arquitetura e metadados de compatibilidade.
- dependency_sources: fontes declarativas, scanners e provedores que informaram requisitos.
- dependency_requirements: vínculo entre consumidor, dependência, escopo, obrigatoriedade e condição.
- dependency_evidence: evidências individuais, método, confiança, resultado e instante.
- dependency_checks: execução de uma verificação e seu estado consolidado.
- dependency_check_items: resultado de cada requisito dentro de uma verificação.
- dependency_providers: provedores conhecidos, tipo, capacidade e estado de disponibilidade.
- dependency_resolutions: ações propostas, autorização, tentativa e resultado verificado.

### 11.2 Regras do banco

- Usar chaves primárias estáveis e chaves estrangeiras.
- Ativar PRAGMA foreign_keys = ON em cada conexão.
- Usar transações para registrar uma verificação e seus itens.
- Não armazenar segredos, tokens ou credenciais de provedores.
- Não tratar caminhos como identidade única de uma dependência.
- Registrar timestamps em formato consistente, preferencialmente UTC.
- Manter evidências históricas; novas verificações não devem apagar silenciosamente resultados anteriores.
- Definir migrações versionadas antes da implementação do banco.
- Não criar uma transação fictícia entre dependencies.sqlite e distributions.sqlite; operações entre bancos devem ter estados recuperáveis e referências estáveis.

O schema SQL definitivo será aprovado junto à implementação e às migrações. Esta lista define entidades e relações conceituais, não afirma que as tabelas já existam.

## 12. Segurança e integridade

A implementação deverá:

- Tratar manifestos, nomes, caminhos, metadados e saídas de ferramentas externas como dados não confiáveis.
- Validar caminhos com as mesmas garantias de segurança exigidas pelo Filesystem Manager.
- Impedir traversal e acesso acidental a caminhos fora do escopo permitido.
- Evitar executar o binário analisado para descobrir dependências.
- Não carregar bibliotecas do programa apenas para inspecioná-las.
- Limitar tamanho e tempo de inspeções.
- Registrar falhas de ferramentas de inspeção sem convertê-las em sucesso.
- Não instalar nem alterar componentes do host sem autorização.
- Não substituir bibliotecas do sistema por cópias internas.
- Não remover dependências compartilhadas ainda utilizadas.
- Invalidar ou repetir verificações quando o contexto relevante mudar.
- Não prometer isolamento ou segurança de execução que o restante do Sandbox ainda não implementa.

## 13. Plataforma e evolução

A primeira plataforma de referência é Linux x86_64. O modelo de dados deve registrar arquitetura e plataforma desde o início para permitir ARM64 e outros sistemas no futuro.

Não assumir que todos os hosts Linux x86_64 compartilham a mesma libc, ABI, loader, versão de kernel ou conjunto de recursos.

## 14. Critérios de conclusão da primeira versão

- [ ] Contrato de entrada e relatório de saída implementados.
- [ ] Modelo híbrido de declaração e descoberta implementado.
- [ ] Registro de fontes e evidências implementado.
- [ ] Categorias INTERNAL, HOST e OPTIONAL implementadas.
- [ ] Escopos de consumidor implementados.
- [ ] Scanner inicial para metadados ELF implementado com limites e sem executar o alvo.
- [x] Implementar sondagem inicial e conservadora de presença de requisitos HOST no Compatibility Checker (sem afirmar ABI/loader compatíveis).\n- [ ] Verificação completa de bibliotecas, loader, arquitetura e ABI implementada.
- [ ] Verificações específicas de recursos do sistema implementadas.
- [ ] Estados READY, MISSING, INCOMPATIBLE, NEEDS_ACTION e UNKNOWN testados.
- [ ] SQLite, chaves estrangeiras, transações e migrações implementados.
- [ ] Interface de provedores definida.
- [ ] Provedor interno integrado ao Distribution Manager.
- [ ] Provedor de consulta do host implementado sem alterações implícitas.
- [ ] Ações de alteração do host protegidas por autorização explícita.
- [ ] Gate de execução integrado ao Core antes do Process Manager.
- [ ] Testes negativos comprovam que UNKNOWN e requisitos obrigatórios não atendidos bloqueiam execução.
- [ ] Testes cobrem declarações conflitantes, dependências opcionais, dependências compartilhadas e alterações de ambiente.
- [ ] Cenário AppImage/FUSE documentado e testado em hosts compatíveis.

## 15. Sequência de implementação

1. [ ] Aprovar e implementar schema SQLite e migrações.
2. [ ] Implementar estruturas C11 de requisitos, evidências e relatórios.
3. [ ] Implementar catálogo e operações transacionais.
4. [ ] Implementar ingestão de declarações.
5. [ ] Implementar scanner ELF inicial.
6. [ ] Implementar verificações de compatibilidade.
7. [ ] Implementar provedores de consulta.
8. [ ] Implementar fluxo de resolução e autorização.
9. [ ] Integrar o gate ao Core e ao Process Manager.
10. [ ] Integrar requisitos das distribuições Rust, Python e GCC.
11. [ ] Criar testes unitários, de integração e negativos.
12. [ ] Validar em Linux x86_64 e documentar limitações observadas.

## 16.1 Implementação inicial existente

Arquivos adicionados:

- `include/grifo_sandbox/dependency.h`: API pública inicial e tipos de estado/categoria.
- `src/runtime/dependency.c`: abertura/criação do catálogo SQLite, schema inicial v1, registro transacional de requisitos declarados, registro de evidências e scanner ELF64 little-endian x86_64.
- `tests/test_dependency.c`: teste inicial de abertura do catálogo, declaração, inspeção ELF e persistência de evidências.
- `Database/.gitkeep`: mantém o diretório destinado aos bancos runtime no repositório.
- `Makefile`: compila o novo objeto na biblioteca e adiciona o alvo de teste, com link explícito a SQLite.

O scanner atual valida cabeçalho ELF, arquitetura x86_64, tabela de segmentos, PT_INTERP e DT_NEEDED com limites de tamanho e leitura por descritores. Ele não executa nem carrega o artefato analisado. As descobertas são registradas como evidências INFERRED e requisitos HOST.

**Limitação deliberada:** o scanner ainda não resolve a busca completa do dynamic loader, RPATH/RUNPATH, cache ld.so, versões de símbolos, dependências carregadas por dlopen, plugins ou recursos de runtime. Por isso, o resultado da inspeção é sempre UNKNOWN. Ele não pode liberar execução.

O banco é criado no caminho informado à API; o diretório pai precisa existir. O diretório padrão previsto pelo projeto é `Database/dependencies.sqlite`. A compilação requer os cabeçalhos de SQLite 3 e a aplicação que utilizar as funções do módulo deve vincular `-lsqlite3`.

A API atual ainda não implementa migrações completas para versões futuras do schema, relatórios completos por requisito, provedor de pacotes, provedor de recursos do sistema, validação pós-resolução nem integração com o Core. O teste inicial passou no CI Ubuntu; isso não substitui testes específicos de compatibilidade, execução em rootfs isolado ou validação em outros hosts.

## 16.2 Compatibility Checker inicial

Arquivos e API:

- `include/grifo_sandbox/dependency.h`: estrutura `gs_dependency_compatibility_result_t` e função `gs_dependency_check_host()`.
- `src/runtime/dependency.c`: consulta requisitos HOST obrigatórios, verifica caminhos absolutos e procura SONAMEs em diretórios x86_64 convencionais; registra `dependency_checks` e `dependency_check_items` em uma transação.
- `tests/test_dependency.c`: valida dependências encontradas e um caminho absoluto de loader deliberadamente ausente.

A função nunca retorna READY: presença de arquivo não comprova compatibilidade de símbolos, libc, ABI ou comportamento do dynamic loader. SONAMEs não encontrados geram UNKNOWN, pois a busca implementada não cobre RPATH/RUNPATH, cache do loader nem todos os diretórios possíveis. Um caminho absoluto obrigatório ausente gera MISSING. Esta implementação é um primeiro diagnóstico, não um gate de execução.

## 16.3 Dependency Tree inicial

A API `gs_dependency_build_tree()` persiste grafos em `dependency_graphs`, `dependency_graph_nodes` e `dependency_graph_edges`. A travessia segue `DT_NEEDED`, deduplica caminhos compartilhados, registra ciclos na pilha ativa e limita a análise a 4096 nós e 64 níveis. `gs_dependency_tree_get_counts()` consulta os totais persistidos. A análise usa o scanner ELF existente e não executa nem carrega bibliotecas. O estado geral permanece UNKNOWN (ou INCOMPATIBLE quando há candidato de nome correspondente com formato/arquitetura ELF incompatível); encontrar candidatos não comprova ABI nem comportamento do loader.

## 16.4 ELF Search Path Analyzer e resolução inicial

A árvore inspeciona `DT_RPATH` e `DT_RUNPATH` em cada ELF analisado e persiste os componentes em `dependency_graph_search_paths`, associados ao nó e ao grafo. O schema SQLite usa `user_version=3`. Cada componente guarda a tag original, o texto declarado, a expansão e um estado (`PROBE_PATH` ou `UNSUPPORTED`). A expansão cobre `$ORIGIN` e `${ORIGIN}`; caminhos absolutos sem tokens também podem ser sondados. Componentes vazios, relativos e tokens dinâmicos não reconhecidos permanecem registrados como não suportados.

A resolução da árvore agora consulta esses caminhos por nó:
1. Se o ELF possui `DT_RUNPATH`, seu `DT_RPATH` é ignorado.
2. Sem `DT_RUNPATH`, os caminhos utilizáveis de `DT_RPATH` são sondados antes dos diretórios extras fornecidos pelo chamador.
3. Os diretórios extras do chamador são sondados antes de `DT_RUNPATH`.
4. Os diretórios convencionais x86_64 são sondados por último.

A busca é limitada às dependências diretas de cada nó visitado. `DT_RUNPATH` não é herdado, como esperado; **a herança de `DT_RPATH` pelos descendentes ainda não está implementada**. Os diretórios extras do chamador são uma lista explícita do Grifo, não uma reprodução integral de `LD_LIBRARY_PATH`.

**Limitações:** não interpreta `$LIB`, `$PLATFORM`, `DF_ORIGIN`, cache do loader, secure-execution, hwcaps, precedência completa do carregador, herança de RPATH, versões de símbolos ou ABI. Também não resolve dependências com barra em `DT_NEEDED`. Encontrar um ELF64 x86_64 ET_DYN é apenas evidência de candidato; não comprova que o loader o escolheria nem que seja compatível. O resultado permanece UNKNOWN (ou INCOMPATIBLE quando aplicável), nunca READY.

## 16.5 Estado real

Existem as implementações parciais descritas nas seções 16.1 a 16.4. Elas não significam que o Dependency Manager esteja funcionalmente completo nem que o gate de execução esteja ativo. Só marcar uma etapa como concluída após código, testes executados e evidências correspondentes.

Consulte também Core, Process Manager, Filesystem Manager, Distribution Manager e Roadmap.
