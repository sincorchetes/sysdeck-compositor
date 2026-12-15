# Protocol pass reports

Raw reports of the protocol-against-XML pass described in `AUDITORIA.md` section 23.

- `report-X.md`: first reading, by one agent per group (A core surfaces, B seat and input, C shells and lock,
  D data and text input, E buffers and capture). Written from reading the code; it contains errors.
- `verify-X.md`: an independent re-check of every finding of the report with the same letter. **Trust the verify file
  over the report.** Findings it refutes are not in `LISTADO-BUGS.md`.

Nothing here was run. Treat every row as "from reading" until a test says otherwise.
