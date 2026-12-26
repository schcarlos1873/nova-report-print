# Protocolo da equipe NovaPrint

Como os agentes do `nova-report-print` se comunicam e trabalham.

## Ciclo

1. **Briefing**: o `nova-print-orchestrator` abre a tarefa (cópia de `tasks/_TEMPLATE.md`) e descreve o objetivo.
2. **Execução**: os agentes especializados fazem a parte deles.
3. **Relatório**: progresso na própria tarefa e relatório final ao concluir.

## Padrões

- **Nível de confiança** em toda conclusão importante: `[Certo]`, `[Provável]` ou `[Palpite]`.
- **Idioma**: pt-BR em comunicação, mensagens do CLI e documentação.
- **Sem commits não pedidos**: não fazer commit nem push sem pedido explícito.
- **Documentação**: toda mudança relevante atualiza README, `CONTRACTS.md` e/ou skills.
- **Segredos**: nunca colocar token real em código, teste, log ou documentação.
- **Impressão real**: só com pedido explícito do usuário; testes usam o backend falso.

## Tarefas

Arquivos em `.claude/team/tasks/`, cada um a partir de `_TEMPLATE.md`.
