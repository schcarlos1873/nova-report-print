# Task

## Task ID: TASK-001
## Assigned Agent: nova-print-orchestrator
## Status: DONE

### Briefing
Criar o CLI `nova-report-print`: conectar no nova-report-server por token de API, renderizar um relatório pelo
nome com parâmetros e imprimir (CUPS, macOS/Linux) e/ou salvar em PDF. Dependências no servidor: TASK-007 do
`nova-report-server` (tokens de API e `page` no render).

### Progress
- [x] cli/config/erros (nova-print-cli)
- [x] cliente, resolução do relatório, parâmetros tipados, recorte de páginas (nova-print-client)
- [x] trait `PrintBackend` + CUPS (nova-print-printing)
- [x] testes unitários + `tests/flow.rs` com wiremock e impressora falsa (nova-print-qa)
- [x] README, config.example.json, CONTRACTS, skills (nova-print-docs)

### Final Report
[Certo] 20 testes passam (14 unitários, 6 de fluxo); clippy sem avisos.
[Certo] Teste manual contra o servidor real: PDF Letter paisagem (792×612 pt), nome do arquivo do servidor,
erros de parâmetro (2), token (3), impressora (6) e conexão (1).
[Provável] Envio real ao `lp`: só os argumentos foram testados; esta máquina não tinha impressora configurada.
