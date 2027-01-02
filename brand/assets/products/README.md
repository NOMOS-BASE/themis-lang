# Product lockups

This directory is the destination for production lockups of Themis products
other than the master THEMIS mark and the existing `THEMIS LANG` lockup.

Create one subdirectory per product, for example `themis-vcs/` or
`themis-database/`, and place the light and inverse SVGs there. Generate them
with [`build_wordmark.py`](../../tools/build_wordmark.py); see
[`extending.md`](../../extending.md) for the rule, commands and checklist.

Generated examples live in [`examples/`](../../examples/README.md). Do not
hand-draw a product wordmark; use the generator so every product shares the
same base wordmark, descriptor placement and compact orbit.
