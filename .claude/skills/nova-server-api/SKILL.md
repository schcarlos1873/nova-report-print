---
name: nova-server-api
description: Contrato da API do nova-report-server usado pelo nova-report-print (token de API, busca, parâmetros, render, erros). Use ao mexer em src/client.rs, src/report.rs ou src/params.rs.
---
# API do nova-report-server para o CLI

Referência completa: `../nova-report-server/docs/API.md`. Resumo em `.claude/team/CONTRACTS.md`.

## Token
- Criado por um administrador em **Usuários → Tokens de API** (`POST /api/v1/api-tokens`). Formato
  `nrt_` + 43 caracteres base64url; aparece uma vez.
- Age como o usuário dono, com as permissões dele. Para o CLI basta o papel `browser`
  (`reports.read` + `reports.execute`).
- Revogado, expirado ou usuário inativo → 401.

## Erros
Envelope `{ "error": "<código>", "message": "<texto>" }`. Mapear para códigos de saída como em `CONTRACTS.md`;
mostrar `message` ao usuário.

## Render
- `parameters` omitidos usam o `defaultValue` do `.nrep`; obrigatório sem valor → 422 (o CLI valida antes).
- `page` substitui papel/orientação só nesta execução; `Custom` → 400.
- O servidor limita execuções simultâneas (503 quando cheio) e o tempo de renderização (504).
