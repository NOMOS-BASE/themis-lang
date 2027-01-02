# Themis Lang brand system

**Status:** Active
**Updated:** 2 January 2027

This directory is the source of truth for the visual identity of Themis Lang and
its product family. It contains the approved marks, exports, font, guidelines
and the tool used to add product lockups such as `THEMIS VCS` or
`THEMIS DATABASE`.

The identity is deliberately monochrome: a heavy geometric stencil wordmark set
in Black Ops One, paired with a thin orbit constellation to its right. The orbit
is a quiet reference to agents, linked evidence and order. The full orbit is
reserved for the THEMIS master mark; product lockups use the compact orbit.

![Themis Lang brand board](assets/board/brand-board.png)

## Which asset to use

| Context | Light surface | Dark surface |
|---|---|---|
| Primary logo: hero, cover, social | [`assets/logos/themis-orbit-primary.svg`](assets/logos/themis-orbit-primary.svg) | [`assets/logos/themis-orbit-primary-inverse.svg`](assets/logos/themis-orbit-primary-inverse.svg) |
| Header, documents, medium sizes | [`assets/logos/themis-orbit-compact.svg`](assets/logos/themis-orbit-compact.svg) | [`assets/logos/themis-orbit-compact-inverse.svg`](assets/logos/themis-orbit-compact-inverse.svg) |
| Full product name | [`assets/logos/themis-orbit-lang.svg`](assets/logos/themis-orbit-lang.svg) | [`assets/logos/themis-orbit-lang-inverse.svg`](assets/logos/themis-orbit-lang-inverse.svg) |
| Wordmark only | [`assets/logos/themis-wordmark.svg`](assets/logos/themis-wordmark.svg) | [`assets/logos/themis-wordmark-inverse.svg`](assets/logos/themis-wordmark-inverse.svg) |
| Icon on a light surface | [`assets/icons/themis-orbit-icon.svg`](assets/icons/themis-orbit-icon.svg) | [`assets/icons/themis-orbit-icon-inverse.svg`](assets/icons/themis-orbit-icon-inverse.svg) |
| Favicon / app icon | [`assets/icons/themis-orbit-icon-badge.svg`](assets/icons/themis-orbit-icon-badge.svg) | same badge works on both |

PNG exports sit next to the SVG files. The favicon set is in
[`assets/icons/favicon/`](assets/icons/favicon/):

- `favicon.ico` (16, 32 and 48 px)
- `favicon-16.png`, `favicon-32.png`, `favicon-48.png`
- `apple-touch-icon-180.png`
- `icon-512.png`

## The website

The MkDocs landing site at https://themislang.dev/ uses:

- `assets/icons/themis-orbit-icon-badge.svg` as the header logo (`theme.logo`);
- `assets/icons/favicon/favicon.ico` as the favicon (`theme.favicon`);
- `assets/logos/themis-orbit-lang.svg` as the landing hero lockup.

The GitHub Pages workflow copies the logo and icon assets into the site under
`/brand/assets/`. When a brand asset changes, re-run the Pages workflow and
check the light and dark rendering on the landing page.

## Sub-products

Do not draw a new wordmark by hand for each product. Keep the THEMIS base
wordmark fixed, add the product name as a right-aligned descriptor below it,
and use the compact orbit. The generator in
[`tools/build_wordmark.py`](tools/build_wordmark.py) implements the rule.

```sh
python3 brand/tools/build_wordmark.py --descriptor VCS \
  --out brand/assets/products/themis-vcs/themis-vcs.svg
```

See [extending.md](extending.md) for the sub-brand rules, commands and
checklist, and [`examples/`](examples/README.md) for generated examples.

## Design rules

- Read [guidelines.md](guidelines.md) before using, cropping, recolouring or
  recreating any mark.
- Do not retype the wordmark; use the outlined SVG assets or the generator.
- Do not add colour accents, gradients, glows, outlines or extra orbit dots.
- Do not mirror or move the orbit. The full orbit belongs to THEMIS; product
  lockups use the compact orbit.
- Keep the supplied clear space and minimum sizes.
- Legal use of the marks is also governed by the
  [trademark policy](../policy/THEMIS-TRADEMARK-POLICY.md).

## Font and licence

The wordmark and descriptors are outlined from Black Ops One. The font is
distributed under the SIL Open Font License 1.1; the font file and licence are
in [`fonts/`](fonts/). Generated SVGs contain paths only and do not require the
font to display. The rest of the repository remains under Apache License 2.0;
see the root [LICENSE](../LICENSE) and [NOTICE](../NOTICE).

## Directory map

| Path | Contents |
|---|---|
| [`assets/logos/`](assets/logos/) | Primary, compact, LANG, wordmark and inverse marks; SVG and PNG |
| [`assets/icons/`](assets/icons/) | T-orbit icons, badge and favicon set |
| [`assets/board/`](assets/board/) | Brand board image and its HTML source |
| [`assets/products/`](assets/products/README.md) | Destination for future product lockups |
| [`fonts/`](fonts/) | Bundled Black Ops One font and OFL licence |
| [`tools/build_wordmark.py`](tools/build_wordmark.py) | Generator for THEMIS + descriptor lockups |
| [`examples/`](examples/README.md) | Generated `THEMIS VCS` and `THEMIS DATABASE` examples |
| [`guidelines.md`](guidelines.md) | Visual identity rules and applications |
| [`extending.md`](extending.md) | How to add new THEMIS products |

## Change process

Brand changes are visual identity changes: update the assets and the brand
board, update the affected guidelines or extension notes, re-run the generator
for product assets when needed, and include the change in the same commit.
Keep the master assets and the generator in sync; do not leave a hand-edited
SVG next to a generated one.
