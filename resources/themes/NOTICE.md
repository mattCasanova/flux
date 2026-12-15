# Credits for the built-in themes

The color values in these files come from the projects below. Flux's
own code is MIT licensed; these palettes keep their authors' terms.

| Theme files | Source | License |
|---|---|---|
| `tokyo-night-neon.toml` | Flux's own variation on Tokyo Night Storm (purple text, pink accents), after Tokyo Night by Enkia, <https://github.com/enkia/tokyo-night-vscode-theme> | MIT, Copyright (c) 2018-present Enkia |
| `tokyo-night-storm.toml` | Flux's long-standing variant of Tokyo Night Storm, after Tokyo Night by Enkia, <https://github.com/enkia/tokyo-night-vscode-theme> | MIT, Copyright (c) 2018-present Enkia |
| `tokyo-night.toml`, `tokyo-night-day.toml` | `extras/alacritty` in tokyonight.nvim by Folke Lemaitre, <https://github.com/folke/tokyonight.nvim> | Apache License 2.0 |
| `catppuccin-mocha.toml`, `catppuccin-macchiato.toml`, `catppuccin-frappe.toml`, `catppuccin-latte.toml` | The official palette, <https://github.com/catppuccin/palette> (`palette.json`) | MIT, Copyright (c) 2021 Catppuccin |

The license texts are in this folder: `LICENSE-APACHE-2.0.txt`,
`LICENSE-MIT-tokyo-night.txt`, `LICENSE-MIT-catppuccin.txt`. Each theme
file names its source in its first lines, and those lines are compiled
into Flux with the theme.

Only the sixteen terminal colors, background, foreground and cursor
are taken from those sources, rewritten into Flux's theme format. Every other color Flux draws with is
worked out by Flux from them.
