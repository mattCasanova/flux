# Icons

Lucide's icons (https://lucide.dev), version 1.92.0, as the
`lucide-static` package on npm has them (`icons/<name>.svg`): the old
Flux's icons and version. Lucide is ISC licensed, with some icons from
Feather under MIT; both texts are in `LICENSE-lucide.txt`.

The files are compiled into Flux and drawn by resvg at the size the
screen asks for (`src/icons.rs`). To add one, download it from
`https://cdn.jsdelivr.net/npm/lucide-static@1.92.0/icons/<name>.svg`,
add it to `Icon` and to the test's list of every icon.

`folder-filled.svg` is not Lucide's: it is its `folder` with `fill` set
to `currentColor`, for a folder in a list.

The folder is not called `icons`: a Mac's usual `.gitignore` line
`Icon?` (Finder's folder-icon file) matches it, and git would skip it.
