# Licença e liberdade de uso do Grifo

## Princípio do projeto

A intenção do Grifo é permitir que pessoas e organizações usem o software com liberdade, sem obrigação de publicar suas próprias modificações.

> **Faça o que quiser. Use quem quiser. Não precisa expor suas modificações.**

O projeto não pretende impor um modelo copyleft como condição para que uma pessoa ou empresa use, adapte, integre ou distribua uma versão modificada do Grifo. A liberdade de uso deve valer para indivíduos, pequenas empresas, organizações grandes, projetos comerciais e projetos comunitários.

## Direção de licenciamento

A preferência manifestada para o projeto é por uma licença permissiva, tendo MIT e BSD-2-Clause como candidatas.

Em linhas gerais, ambas permitem:
- uso pessoal, acadêmico, comunitário e comercial;
- modificação e redistribuição;
- integração em produtos proprietários ou de código fechado;
- distribuição de versões modificadas sem obrigação de publicar o código-fonte dessas modificações.

As licenças permissivas continuam exigindo o cumprimento de suas condições, incluindo a preservação dos avisos de copyright e do texto da licença nas redistribuições aplicáveis. Elas também incluem limitações de garantia e responsabilidade.

## Decisão ainda pendente

Este documento registra a filosofia e a direção desejada, mas **não declara que o repositório já está licenciado sob MIT ou BSD**.

A escolha definitiva deverá ser feita pelo mantenedor antes da publicação formal da licença. Nesse momento, será necessário:
1. escolher MIT ou BSD-2-Clause;
2. adicionar o texto integral da licença escolhida em um arquivo `LICENSE`;
3. conferir avisos de copyright e licenças de componentes de terceiros;
4. documentar separadamente as obrigações de dependências, bibliotecas, modelos e serviços externos.

A licença do Grifo não altera automaticamente as licenças de suas dependências, modelos, dados, APIs ou serviços integrados.

## Código aberto e proteção dos usuários

O projeto não considera o funcionamento interno do Grifo um segredo que precise ser escondido. Arquitetura, algoritmos, esquemas SQLite, formatos, módulos e decisões técnicas podem ser documentados publicamente.

A proteção necessária deve se concentrar nos dados privados de cada instalação e de cada usuário, especialmente:
- chaves de API;
- tokens de acesso;
- senhas e credenciais;
- dados privados armazenados localmente;
- informações que o usuário não autorizou a compartilhar.

A transparência do código não autoriza a exposição dessas informações. Logs, relatórios de diagnóstico, exemplos, documentação e backups compartilhados devem evitar credenciais reais.

## Regra para decisões futuras

Ao avaliar bibliotecas, ferramentas e integrações, o Grifo deve verificar suas licenças e compatibilidade, sem rejeitar automaticamente uma dependência apenas por ser comercial, paga ou mantida por uma empresa. A escolha deve considerar liberdade de uso, adequação técnica, segurança, manutenção e as obrigações reais da licença.

---

**Status:** filosofia e preferência permissiva registradas; licença jurídica definitiva ainda não selecionada.
