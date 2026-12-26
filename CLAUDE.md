# nova-report-print

CLI em Rust que renderiza relatórios no `nova-report-server` (pasta irmã `../nova-report-server`) e imprime via
CUPS ou salva PDF. Uso e opções: `README.md`. Contratos: `.claude/team/CONTRACTS.md`.

## Regras da equipe
Siga `.claude/team/PROTOCOL.md`: pt-BR, nível de confiança (`[Certo]`/`[Provável]`/`[Palpite]`), **nada de commit
ou push sem pedido explícito**, toda mudança relevante documentada, tarefas em `.claude/team/tasks/`.

## Comandos
- `cargo build`, `cargo test`, `cargo clippy --all-targets`
- Teste manual: subir um `nova-report-server` de teste e criar um token em Usuários → Tokens de API.

## Mapa
| Arquivo | Conteúdo | Agente |
| :--- | :--- | :--- |
| `src/cli.rs`, `src/config.rs`, `src/error.rs`, `src/main.rs` | argumentos, config, códigos de saída, logs | `nova-print-cli` |
| `src/client.rs`, `src/report.rs`, `src/params.rs`, `src/pdf.rs` | API do servidor, relatório, parâmetros, páginas do PDF | `nova-print-client` |
| `src/pages.rs` | `--pages` | `nova-print-client` |
| `src/print/` | trait `PrintBackend` e CUPS | `nova-print-printing` |
| `src/lib.rs` | fluxo (`run`) | `nova-print-orchestrator` |
| `tests/flow.rs` | fluxo com wiremock e impressora falsa | `nova-print-qa` |

Skills: `cups-printing`, `nova-server-api`.

## Cuidados
- Token só por variável, `--token-file` ou config; nunca em argumento, log ou teste.
- Papel/orientação são aplicados pelo servidor (`page` no render); não reimplementar layout no CLI.
- Não imprimir de verdade sem pedido do usuário.
