---
name: cups-printing
description: Opções do CUPS (lp/lpstat) usadas pelo nova-report-print para imprimir PDFs no macOS e Linux. Use ao mexer em src/print/ ou ao diagnosticar falhas de impressão.
---
# Impressão com CUPS

## Consultar impressoras
- `lpstat -e`: um destino por linha (sai com erro e "No destinations added." se não houver nenhum).
- `lpstat -p <nome>`: estado da impressora; `lpstat -d`: destino padrão.
- Rodar com `LC_ALL=C` para a saída não vir traduzida.

## Enviar (`lp`)
| Opção do CLI | Argumento do `lp` |
| :--- | :--- |
| `--printer X` | `-d X` |
| `--copies n` | `-n n` (+ `-o collate=true` se n > 1) |
| título | `-t "<nome do relatório>"` |
| `--pages 1-3,5` | `-o page-ranges=1-3,5` |
| `--duplex none/long/short` | `-o sides=one-sided` / `two-sided-long-edge` / `two-sided-short-edge` |
| `--color color/grayscale` | `-o print-color-mode=color` / `monochrome` (em `auto`, nada) |
| `--paper-size A4` | `-o media=A4` (só se informado) |

- Orientação **não** vai para o `lp`: o servidor já renderiza o PDF na orientação pedida. Mandar
  `orientation-requested` giraria de novo.
- Saída de sucesso: `request id is <fila>-<n> (1 file(s))`.
- O `lp` lê o arquivo antes de retornar: o temporário pode ser apagado logo depois.

## Diagnóstico
- Fila: `lpstat -o`; cancelar: `cancel <id>`; log: `/var/log/cups/error_log`.
- Opções aceitas por uma impressora: `lpoptions -p <nome> -l`.
