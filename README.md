# nova-report-print

Linha de comando que renderiza um relatório do **nova-report-server** e o imprime (CUPS, macOS e Linux) e/ou
salva em PDF.

## Instalação

```sh
cargo build --release
# binário: target/release/nova-report-print
```

## Preparação no servidor (uma vez)

1. Em **Usuários**, crie um usuário de serviço (ex.: `svc-print`) com o papel `browser`.
2. Em **Usuários → Tokens de API → Novo token**, escolha esse usuário. Copie o token (`nrt_...`): ele aparece uma vez.
3. Guarde o token num arquivo só seu:
   ```sh
   mkdir -p ~/.config/nova-report-print
   (umask 077; pbpaste > ~/.config/nova-report-print/nova-report-print.token)   # ou cole com um editor
   cp config.example.json ~/.config/nova-report-print/config.json               # ajuste server e printer
   ```

O token nunca é aceito na linha de comando (ficaria no histórico do shell e no `ps`). Use o config
(`token_file` ou `token`), `--token-file` ou a variável `NOVA_REPORT_TOKEN`.

## Exemplos

```sh
# imprimir 2 cópias, frente e verso, em tons de cinza
nova-report-print --report "Etiqueta Expedição" --param cliente=ACME --param start=2026-12-01 \
  --print --printer HP_LaserJet --copies 2 --duplex long --color grayscale

# salvar PDF em Carta paisagem, só as páginas 1 a 3 e 5
nova-report-print --report /Expedicao/Etiqueta --pdf-output ./etiqueta.pdf \
  --paper-size Letter --orientation landscape --pages 1-3,5

# conferir tudo sem gravar nem imprimir
nova-report-print --report Etiqueta --param cliente=ACME --print --printer HP_LaserJet --dry-run

# impressoras disponíveis
nova-report-print --list-printers
```

## Opções

| Opção | Descrição |
| :--- | :--- |
| `--report-server <url>` | Servidor (ex.: `http://localhost:8080`). Também `NOVA_REPORT_SERVER` ou `server` no config |
| `--report <nome>` | Nome do relatório, ou `/Pasta/Nome`. O nome é comparado sem diferenciar maiúsculas |
| `--folder <pasta>` | Pasta, quando há relatórios com o mesmo nome em pastas diferentes |
| `--print` | Imprime; exige `--printer` (ou `printer` no config) |
| `--printer <nome>` | Impressora, como em `lpstat -e` |
| `--param chave=valor` | Repetível. Convertido pelo tipo do parâmetro (data `AAAA-MM-DD` ou `DD/MM/AAAA`). Em parâmetro de vários valores, repita a chave ou separe por vírgula |
| `--orientation portrait\|landscape` | Se omitida, a do relatório |
| `--paper-size A3\|A4\|A5\|Letter\|Legal` | Se omitido, o do relatório. O servidor refaz o layout no papel novo |
| `--copies <n>` | Cópias (padrão 1) |
| `--pdf` | Salva o PDF com o nome sugerido pelo servidor, na pasta atual |
| `--pdf-output <caminho>` | Caminho do PDF (implica `--pdf`) |
| `--pages 1-3,5` | Páginas (padrão `0` = todas). Recorta o PDF salvo e vai como `page-ranges` na impressão |
| `--duplex none\|long\|short` | Frente e verso (padrão `none`) |
| `--color auto\|color\|grayscale` | Cor (padrão `auto` = o padrão da impressora) |
| `--timeout <segundos>` | Limite para renderizar e enviar à fila (padrão 30) |
| `--dry-run` | Valida, renderiza e mostra o que seria feito, sem gravar nem imprimir |
| `--verbose`, `--quiet`, `--no-color` | Logs no stderr: detalhes, só erros, sem cores (também `NO_COLOR`) |
| `--config <caminho>` | Arquivo de configuração (padrão `~/.config/nova-report-print/config.json`, se existir) |
| `--token-file <caminho>` | Arquivo com o token |
| `--list-printers` | Lista as impressoras e sai |

## Configuração

Precedência: linha de comando > variáveis de ambiente > arquivo > padrões.

```json
{
  "server": "http://localhost:8080",
  "token_file": "nova-report-print.token",
  "printer": "HP_LaserJet",
  "timeout_secs": 30
}
```

`token_file` relativo é resolvido a partir da pasta do config. O CLI avisa se o arquivo com o token puder ser lido
por outros usuários (use `chmod 600`). Campo desconhecido no config é erro.

## Códigos de saída

| Código | Situação |
| :--- | :--- |
| 0 | ok |
| 1 | outro erro (rede, disco) |
| 2 | uso ou validação (argumentos, parâmetros, páginas, config) |
| 3 | autenticação (token ausente, recusado ou sem permissão) |
| 4 | relatório não encontrado |
| 5 | falha de renderização no servidor |
| 6 | impressora inexistente ou falha do `lp` |
| 7 | tempo limite |

## Desenvolvimento

```sh
cargo test                  # unitários + tests/flow.rs (wiremock e impressora falsa)
cargo clippy --all-targets
```

Estrutura de agentes em `.claude/` (ver `CLAUDE.md`).


## Exemplos testados.

``` bash
$ ./nova-report-print --report /MES/rotulo_bob_540 --param "bobina=SZ9A0608015001" --pdf-output ../../output/SZ9A0608015001.pdf --config ../../config.json

$ ./nova-report-print --report /Vendas/vendas_zebrado --pdf-output ../../output/etiqueta.pdf --config ../../config.json  

$ cargo run -- --report rotulo_bob_540 --param "bobina=SZ9A0608015001" --pdf-output output/SZ9A0608015001.pdf --config config.json --verbose
```