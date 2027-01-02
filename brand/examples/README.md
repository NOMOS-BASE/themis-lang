# Generated product examples

These files validate the product-family rule in
[`extending.md`](../extending.md). They are generated examples, not released
products.

- `themis-vcs.svg` / `.png` and `themis-vcs-inverse.svg` / `.png`
- `themis-database.svg` / `.png` and `themis-database-inverse.svg` / `.png`
- `examples.png` - preview board for the two examples

Regenerate them from the repository root:

```sh
python3 brand/tools/build_wordmark.py --descriptor VCS \
  --out brand/examples/themis-vcs.svg
python3 brand/tools/build_wordmark.py --descriptor VCS --theme inverse \
  --out brand/examples/themis-vcs-inverse.svg
python3 brand/tools/build_wordmark.py --descriptor DATABASE \
  --out brand/examples/themis-database.svg
python3 brand/tools/build_wordmark.py --descriptor DATABASE --theme inverse \
  --out brand/examples/themis-database-inverse.svg
```

The descriptor inherits the rule from
[`guidelines.md`](../guidelines.md): uppercase, right-aligned under `THEMIS`,
compact orbit, shared icon. Production assets belong under
[`assets/products/`](../assets/products/README.md).
