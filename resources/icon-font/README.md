# Icons

`lucide-subset.ttf` holds the icons Flux draws, cut from the icon font
of [Lucide](https://lucide.dev) 1.92.0 (`lucide-static` on npm,
`font/lucide.ttf`). Lucide is ISC licensed, with some icons from
Feather under MIT; both texts are in `LICENSE-lucide.txt`.

The subset carries its own family name, "Flux Icons", so a Lucide font
installed on the system is never used in its place, and its glyphs'
left bearings are corrected (the source font's are all zero, which
draws every icon flush left).

The font is compiled into Flux. Each icon is one glyph at a private
code point, listed in `crates/flux-renderer/src/atlas/icons.rs`.

## Adding an icon

1. Look up its code point in `font/codepoints.json` of the same
   Lucide version (code points move between versions: when updating
   Lucide, check every one).
2. Add it to the list below and to `icons.rs`.
3. Rebuild the subset (needs Python with `fonttools`):

   ```
   python3 resources/icon-font/subset.py path/to/lucide.ttf \
     resources/icon-font/lucide-subset.ttf \
     E151,E154,E20A,E181,E12A,E0D7,E0E2,E1B2,E06F,E06D,E09A,E1DD,E284,E13D,E06C,E059,E0C0,E29A,E098,E439,E113,E0F9,E193,E178,E11E,E09E,E1F9,E18E,E148,E14D
   ```

A test checks that every icon in `icons.rs` has a glyph in the font.
