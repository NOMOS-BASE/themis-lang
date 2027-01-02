# Themis Lang brand guidelines

**Status:** Active
**Updated:** 2 January 2027

These guidelines cover the visual identity of Themis Lang and its product
family. They are non-normative with respect to language semantics and the
specification set; the [documentation index](../spec/documentation-index.md)
owns that authority. For the asset list, start at
[`README.md`](README.md).

## 1. The mark

The identity has two parts:

- **Wordmark.** `THEMIS` in heavy geometric capitals, set in Black Ops One and
  delivered as outlines. It is always written as one word and never lowercased.
- **Orbit.** A thin grey orbit to the right of the wordmark with a constellation
  of dots and small squares and one large solid anchor dot. It suggests agents,
  linked evidence and the order of a system.

The two parts are one mark. Do not separate the orbit from the wordmark to use
it as a standalone symbol. The family icon is the separate `T + orbit` mark
described in section 6.

The reference-style origin of the mark is the stencil wordmark plus orbit.
The approved version uses Black Ops One; do not substitute another display
face or mix in a second typeface.

## 2. Variants and when to use them

| Variant | File prefix | Use |
|---|---|---|
| Primary | `themis-orbit-primary` | Hero, cover, social card, large-format mark; full three-tier orbit |
| Compact | `themis-orbit-compact` | Website header, documents and medium sizes; one arc and fewer dots |
| Full-name lockup | `themis-orbit-lang` | When the full product name must appear in the mark; `LANG` sits below the wordmark |
| Wordmark only | `themis-wordmark` | Very small or very narrow placements, engraving, one-colour production |
| Icon | `themis-orbit-icon` | Standalone family icon on a light or dark surface |
| Icon badge | `themis-orbit-icon-badge` | Favicon, app icon and avatar; black tile with the white icon |

Use `-inverse` files on dark surfaces. The icon badge carries its own black tile
and works on both light and dark backgrounds. Full-name lockups for new
products are generated as described in [extending.md](extending.md).

## 3. Colour

The identity is monochrome. The assets contain a small gray ramp; use them as
provided rather than recolouring individual elements.

| Token | Hex | Role |
|---|---|---|
| Ink | `#050505` | Wordmark, large anchor dot, primary dots on light surfaces |
| Graphite | `#6E6E70` | Secondary orbit dots |
| Silver | `#BCBCBE` | Outer orbit arc on light surfaces |
| Paper | `#FFFFFF` | Light background |
| Chalk | `#F4F4F4` | Wordmark and primary dots on dark surfaces |
| Slate | `#8A8A8C` | Outer orbit arc on dark surfaces |

Do not add colour accents, gradients, textures, glows, shadows or outlines.
Do not place the standard (black) mark on a mid-gray or busy background; use a
light surface, a dark surface with the inverse mark, or the icon badge.

## 4. Clear space and minimum sizes

The wordmark cap height in the supplied 1140 x 800 lockups is 160 units.
Let **x** be the rendered cap height of `THEMIS`.

- Keep clear space of at least **0.5x** around the full lockup, including the
  orbit. Do not crop the orbit to save space; choose the compact or wordmark-only
  variant instead.
- Use the icon badge as supplied; do not crop or redraw its tile. Keep at least
  25% of the badge width clear around it when placing it next to another mark.
- Suggested minimum widths: primary and full-name lockups 360 px (45 mm in
  print); compact 240 px (30 mm); wordmark only 160 px (20 mm).
- Minimum digital icon sizes: badge 16 px, transparent icon 32 px. Below 24 px,
  prefer the badge for contrast.

Check the actual surface and viewing distance. If a mark is not legible at the
minimum size, move to the next simpler variant rather than adding contrast or
removing parts of the mark.

## 5. Typography

- The wordmark and every product descriptor use **Black Ops One**, uppercase.
  The wordmark is always used from the outlined SVG; never retype it.
- The default descriptor is 42 units cap height at 20 units tracking,
  right-aligned under `THEMIS` with its baseline at y=550 in the 1140 x 800
  canvas. The generator shrinks it only when a long descriptor would overflow
  the lockup.
- Do not use Black Ops One for body text, navigation or code. The site and
  documentation keep their existing text typography.
- Do not add italics, faux bold, outline effects or letterspacing changes to
  the wordmark.

## 6. Icon, avatar and favicon

- The family icon is the `T` from the wordmark with the compact orbit and anchor
  dot. It is shared by all Themis products; do not replace the `T` with a
  product initial for a sub-product.
- Use [`assets/icons/themis-orbit-icon-badge.svg`](assets/icons/themis-orbit-icon-badge.svg)
  when a tile is needed, and the favicon files in
  [`assets/icons/favicon/`](assets/icons/favicon/) for browser and app use.
- Use [`assets/icons/themis-orbit-icon.svg`](assets/icons/themis-orbit-icon.svg)
  on light backgrounds and
  [`assets/icons/themis-orbit-icon-inverse.svg`](assets/icons/themis-orbit-icon-inverse.svg)
  on dark backgrounds when a tile is not wanted.
- Do not add badges, letters, numbers or extra dots to the icon. The shared
  icon is the constant; product names live in the wordmark lockup.

## 7. Product family and sub-brands

The family rule is: one master wordmark, one descriptor, one compact orbit.

- Use the generator in [`tools/build_wordmark.py`](tools/build_wordmark.py).
- Put the product name in the descriptor, uppercase, right-aligned under
  `THEMIS`, for example `THEMIS VCS` or `THEMIS DATABASE`.
- Use the compact orbit for every product lockup. The full orbit is reserved for
  the THEMIS master mark.
- Keep the base wordmark and icon unchanged. A request for a different icon or
  a different base wordmark is a new identity proposal, not a routine product
  variant.
- Follow the commands and checklist in [extending.md](extending.md).

Generated examples live in [`examples/`](examples/README.md), including the
`THEMIS VCS` and `THEMIS DATABASE` lockups.

## 8. Website application

The MkDocs site at https://themislang.dev/ uses the badge as its header logo and
the favicon set for browser tabs. The landing page opens with the
`THEMIS LANG` lockup. The GitHub Pages workflow copies the logo and icon assets
into the site and rewrites the landing asset path. Keep these files in sync
with the brand assets:

- [`mkdocs.yml`](../mkdocs.yml) (`theme.logo`, `theme.favicon`)
- [`.github/workflows/pages.yml`](../.github/workflows/pages.yml)
- [`docs/landing.md`](../docs/landing.md)

Do not place the wordmark over the navigation, search bar or page text. Do not
use the full orbit in the header; use the badge at header size.

## 9. Prohibited changes

- Do not stretch, squeeze, skew, rotate or mirror any asset.
- Do not recolor, gradient, outline, shadow, glow or texture the mark.
- Do not move, add or remove orbit arcs, dots or squares in a checked-in asset.
- Do not crop the orbit or place text inside its negative space.
- Do not use the mark to imply endorsement beyond the trademark policy.
- Do not replace the outlined SVG with a live-text version.

For use questions not covered here, open a discussion with the maintainers
before publishing a new lockup.
