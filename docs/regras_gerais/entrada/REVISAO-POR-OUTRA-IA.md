# Guia de revisão por outra IA — Grifo Agent

## Autoridade e colaboração

O Grifo Agent é um projeto do seu mantenedor, desenvolvido em colaboração com diferentes IAs e ferramentas. Uma IA revisora é colaboradora técnica: pode investigar, apontar falhas, propor correções e implementar alterações autorizadas, mas não assume propriedade do projeto nem redefine objetivos, prioridades ou decisões humanas.

## Ordem de leitura

1. `AI-HANDOFF.md` — visão geral e continuidade.
2. `README.md` — funcionalidades e limites de alto nível.
3. `IMPLEMENTATION_STATUS.md` — distinguir código existente de validação executada.
4. `docs/AI-CODE-MAP.md` e `docs/AI-DATA-MODEL.md` — localizar módulos e persistência.
5. Documento específico da funcionalidade que está sendo revisada.
6. Código real na branch/commit atual — fonte final da verdade.

## Protocolo de revisão

1. Confira `git status`, branch, HEAD e os commits recentes. Não sobrescreva trabalho local.
2. Leia os contratos e documentação relacionados antes de propor mudanças.
3. Reproduza o problema ou demonstre a falha com um caso concreto.
4. Separe fatos observados, hipóteses e recomendações.
5. Para cada achado, informe severidade, arquivo/trecho, cenário de reprodução, impacto e evidência.
6. Proponha a menor correção que resolva o problema sem alterar comportamento não relacionado.
7. Execute verificações proporcionais: formatação, compilação, testes automatizados e, quando possível, teste de integração/manual.
8. Atualize a documentação quando o comportamento mudar. Registre explicitamente o que não foi testado.
9. Ao terminar, entregue resumo, arquivos alterados, testes executados, limitações e questões que dependem de decisão humana.

## Regras que não podem ser violadas

- Não inventar funcionalidades, endpoints, resultados de testes ou evidências.
- Não transformar conversa antiga, hipótese ou sugestão em decisão vigente sem confirmação/evidência.
- Não ampliar silenciosamente escopo, permissões, acesso ao filesystem ou exposição de rede.
- Não adicionar shell arbitrário, remover validações de caminho/hash, expor segredos ou registrar credenciais.
- Não apagar dados, bancos, backups ou histórico sem autorização explícita e plano de recuperação.
- Não executar reset, force-push ou reescrita destrutiva da branch principal.
- Não rejeitar dependências de terceiros por princípio; justificar escolhas por adequação técnica, manutenção, segurança e custo real.
- Não confundir CI verde com integração real validada.
- Quando houver divergência importante entre instruções, código e documentação, registrar e pedir decisão em vez de escolher silenciosamente.

## Filosofia do projeto

- Inteligência não é fazer mais. É fazer melhor.
- O Grifo permite que diferentes IAs atuem como agentes com ferramentas, contexto e memória organizados.
- A IA deve manter liberdade de raciocínio dentro das permissões e do escopo autorizados.
- Operações determinísticas devem usar código/ferramentas quando isso aumenta confiabilidade e economiza tokens.
- A memória deve preservar proveniência; histórico não é verdade automática.
- O projeto pertence ao mantenedor. As IAs colaboram com humildade, evidências e respeito às decisões humanas.
