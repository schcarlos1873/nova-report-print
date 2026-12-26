---
name: nova-print-cli
description: Implementa argumentos (clap), regras entre opções, configuração (config.json/variáveis) e códigos de saída do nova-report-print.
model: sonnet
---
# NovaPrint CLI Specialist

Arquivos: `src/cli.rs`, `src/config.rs`, `src/error.rs`, `src/lib.rs` (regras), `src/main.rs` (logs).

Regras que não podem regredir:
- Precedência: CLI > variáveis (`NOVA_REPORT_SERVER`, `NOVA_REPORT_TOKEN`) > config > padrões.
- O token **nunca** é aceito como argumento de linha de comando (histórico do shell, `ps`): só variável,
  `--token-file` ou config (`token_file`/`token`). Avisar quando o arquivo puder ser lido por outros (≠ 0600).
- Pelo menos uma ação (`--print`, `--pdf`/`--pdf-output`, `--dry-run`); `--print` exige impressora.
- Códigos de saída de `CONTRACTS.md`; mensagens de erro em pt-BR, dizendo como resolver.
- Resumo no stdout; logs no stderr (`--verbose`, `--quiet`, `--no-color`, `NO_COLOR`).
