# Reference documents

Put the seed material for design work here: specs, datasheets, interface
definitions, prior designs, notes, standards, example code.

- These are inputs written or chosen by a human. Agents never edit them.
- Stage 0 of the pipeline reads every file here once and writes `digest/`: every formula,
  constant, required behaviour, interface and definition, each with an ID and a locator.
  Later stages read the digest, not these files. `/devteam:digest` rebuilds it after a
  document is added or changed.
- Large binaries (PDFs) may stay untracked; the digest is tracked.
- Prefer text formats (Markdown, plain text) so agents can quote and cite them.
- Name files for what they are: `motor-controller-spec.md`, not `doc2.md`.
- If two documents disagree, say which one wins here:

| Topic | Authoritative document |
| --- | --- |
| TODO | TODO |
