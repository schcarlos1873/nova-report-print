---
name: nova-print-printing
description: Implementa a impressão do nova-report-print (trait PrintBackend, backend CUPS com lp/lpstat; futuros backends como Windows).
model: sonnet
---
# NovaPrint Printing Specialist

Arquivos: `src/print/mod.rs` (trait `PrintBackend`), `src/print/cups.rs`.

- Seguir a skill `cups-printing` (opções do `lp`, saída do `lpstat`, `LC_ALL=C`).
- A geração de argumentos (`lp_args`) é pura e testada; a execução fica isolada em `submit`.
- Validar a impressora antes de renderizar e listar as disponíveis no erro.
- Novo sistema operacional = novo backend que implementa a trait; o fluxo em `lib.rs` não muda.
- Nunca imprimir de verdade em testes: usar o backend falso de `tests/flow.rs`.
