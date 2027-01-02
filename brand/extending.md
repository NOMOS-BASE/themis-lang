# Extending the Themis product family

**Status:** Active
**Updated:** 2 January 2027

Themis product names share one visual family. `THEMIS` is the fixed base
wordmark; the product name is a descriptor under it, and the compact orbit stays
on the right. This keeps `THEMIS LANG`, `THEMIS VCS`, `THEMIS DATABASE` and
later products recognisably related.

## 1. The rule

- Base wordmark: `THEMIS`, unchanged, same path data and spacing as the master.
- Descriptor: uppercase Black Ops One, right-aligned below the wordmark.
- Orbit: compact (one arc and the reduced constellation). The full orbit is
  reserved for the THEMIS master mark.
- Icon: the shared `T + orbit` icon. Do not replace the `T` with product
  initials.
- Surface: generate a light file, and an inverse file when the product will be
  used on dark surfaces.

## 2. Generate a lockup

Requirements: Python 3 and `fonttools`.

```sh
python3 -m pip install fonttools
```

Build a light lockup:

```sh
python3 brand/tools/build_wordmark.py --descriptor VCS \
  --out brand/assets/products/themis-vcs/themis-vcs.svg
```

Build the dark-surface variant:

```sh
python3 brand/tools/build_wordmark.py --descriptor VCS --theme inverse \
  --out brand/assets/products/themis-vcs/themis-vcs-inverse.svg
```

The tool writes the same 1140 x 800 SVG canvas as the master lockups. It
outlines the text from [`fonts/BlackOpsOne-Regular.ttf`](fonts/BlackOpsOne-Regular.ttf);
the generated file does not need a font installed. `--out` is optional; without
it the SVG is written to standard output.

| Option | Values | Default | Meaning |
|---|---|---|---|
| `--descriptor` | Uppercase text, up to 32 characters | required | Product name placed below `THEMIS` |
| `--theme` | `light`, `inverse` | `light` | Surface variant |
| `--out` | File path | standard output | Output SVG |

The descriptor starts at 42 units cap height with 20 units tracking. If it
would exceed 90% of the wordmark width, the tool reduces the descriptor and its
tracking proportionally. A descriptor that would have to go below 20 units cap
height is rejected; shorten it or request a custom layout.

## 3. Worked examples

These two are generated examples, not released products; they live in
[`examples/`](examples/README.md).

| Example | Light | Dark surface |
|---|---|---|
| THEMIS VCS | [`examples/themis-vcs.svg`](examples/themis-vcs.svg) | [`examples/themis-vcs-inverse.svg`](examples/themis-vcs-inverse.svg) |
| THEMIS DATABASE | [`examples/themis-database.svg`](examples/themis-database.svg) | [`examples/themis-database-inverse.svg`](examples/themis-database-inverse.svg) |

The existing `THEMIS LANG` asset in
[`assets/logos/themis-orbit-lang.svg`](assets/logos/themis-orbit-lang.svg) uses
the same rule. Regenerating with `--descriptor LANG` is visually equivalent;
the checked-in master uses the same paths and compact orbit.

![Generated sub-brand examples](examples/examples.png)

## 4. Naming and placement

- Use lowercase hyphenated file names for production assets, for example
  `themis-vcs.svg` and `themis-vcs-inverse.svg`.
- Place production product lockups under
  `brand/assets/products/<product>/` and add the product to the brand README.
  The folder is described in [`assets/products/README.md`](assets/products/README.md).
- Keep the master assets in [`assets/logos/`](assets/logos/) for THEMIS and its
  current `LANG` lockup. Do not mix generated product files into the master
  folder without a documented reason.
- Add a short usage row or table to the product's documentation when it ships.

## 5. Checklist before shipping a product

1. Generate light and inverse lockups.
2. Check the full name at the minimum width from [guidelines.md](guidelines.md):
   a product lockup should stay legible at 360 px wide.
3. Confirm the descriptor is uppercase, right-aligned and does not collide with
   the orbit.
4. Use the compact orbit and the shared icon; no custom T or extra dots.
5. Add the product to the brand README and, if it is public, to the relevant
   product documentation.
6. When the product has a website, copy the light/inverse files into its asset
   pipeline and verify both themes.
7. If the product needs a different icon or a different base wordmark, write a
   proposal first; do not modify the master identity in place.

## 6. Limits and known gaps

- The generator produces the stacked lockup only; there is no inline
  `THEMIS PRODUCT` one-line variant yet. Use the stacked system for product
  marks and ask for a proposal if a one-line wordmark is required.
- The generator emits SVG only. Raster exports for current assets were made
  from the SVGs; convert new SVGs with the preferred export tool if PNG is
  needed for a platform.
- The 32-character limit and automatic shrink are deliberate limits against
  accidental distortion. Very long product names should use a shorter
  descriptor approved by the maintainers.
