# Contratos do nova-report-print

## Com o nova-report-server (`/api/v1`)

Autenticação: `Authorization: Bearer nrt_...` (token de API criado em Usuários → Tokens de API).

| Uso | Rota | Observação |
| :--- | :--- | :--- |
| Achar o relatório | `GET /reports?q=<nome>&recursive=true&limit=500` | `[{id, name, folder, ...}]` |
| Parâmetros | `GET /reports/{id}/parameters` | `[{name, type, label, required, defaultValue, multiValue}]` |
| Renderizar | `POST /reports/{id}/render` | `{format:"pdf", parameters:{...}, page?:{paperSize?, orientation?}}` → PDF, `X-Execution-Id`, `Content-Disposition` |

Tipos de parâmetro: `string`, `int`, `float`, `bool`, `date`, `datetime`.
`page.paperSize`: `A3`, `A4`, `A5`, `Letter`, `Legal`; `page.orientation`: `portrait`, `landscape`.

## Códigos de saída

| Código | Situação | Erro HTTP de origem |
| :--- | :--- | :--- |
| 0 | ok | |
| 1 | outro erro (rede, disco, resposta inesperada) | 5xx |
| 2 | uso ou validação (argumentos, parâmetros, páginas, config) | 400 |
| 3 | autenticação (token ausente, recusado ou sem permissão) | 401, 403 |
| 4 | relatório não encontrado | 404 |
| 5 | falha de renderização | 422, 503 |
| 6 | impressora inexistente ou falha do `lp` | |
| 7 | tempo limite | 504 ou `--timeout` |

## Configuração

Precedência: CLI > `NOVA_REPORT_SERVER`/`NOVA_REPORT_TOKEN` > `--config` (ou
`~/.config/nova-report-print/config.json`) > padrões. Campos do config: `server`, `token`, `token_file`
(relativo à pasta do config), `printer`, `timeout_secs`. Campo desconhecido é erro.
