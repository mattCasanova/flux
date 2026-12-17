# Credits for the built-in themes

The color values in these files come from the projects below. Flux's
own code is MIT licensed; these palettes keep their authors' terms.

| Theme files | Source | License |
|---|---|---|
| `tokyo-night-neon.toml` | Flux's own variation on Tokyo Night Storm (purple text, pink accents), after Tokyo Night by Enkia, <https://github.com/enkia/tokyo-night-vscode-theme> | MIT, Copyright (c) 2018-present Enkia |
| `tokyo-night-storm.toml` | Flux's long-standing variant of Tokyo Night Storm, after Tokyo Night by Enkia, <https://github.com/enkia/tokyo-night-vscode-theme> | MIT, Copyright (c) 2018-present Enkia |
| `tokyo-night.toml`, `tokyo-night-day.toml` | `extras/alacritty` in tokyonight.nvim by Folke Lemaitre, <https://github.com/folke/tokyonight.nvim> | Apache License 2.0 |
| `catppuccin-mocha.toml`, `catppuccin-macchiato.toml`, `catppuccin-frappe.toml`, `catppuccin-latte.toml` | The official palette, <https://github.com/catppuccin/palette> (`palette.json`) | MIT, Copyright (c) 2021 Catppuccin |
| `gruvbox-dark.toml` | gruvbox by morhetz, <https://github.com/morhetz/gruvbox> (`colors/gruvbox.vim`) | MIT/X11, as its README says |
| `nord.toml` | Nord by Sven Greb, <https://github.com/nordtheme> (`alacritty`, `visual-studio-code`). Changed for Flux: five bright colors, lightened to differ from the normal ones | MIT, Copyright (c) 2016-present Sven Greb |
| `dracula.toml` | Dracula, <https://draculatheme.com> (`dracula/alacritty`, `dracula/visual-studio-code`) | MIT, Copyright (c) 2018 Dracula Theme |
| `rose-pine.toml` | Rosé Pine, <https://rosepinetheme.com> (`rose-pine/alacritty`, `rose-pine/palette`). Changed for Flux: the bright colors, to differ from the normal ones | MIT, Copyright (c) Rosé Pine |
| `everforest-dark.toml` | Everforest by sainnhe, <https://github.com/sainnhe/everforest>. Changed for Flux: bright black, to be seen, and the other bright colors, to differ from the normal ones | MIT, Copyright (c) 2019 sainnhe |
| `kanagawa.toml` | kanagawa.nvim by Tommaso Laurenzi, <https://github.com/rebelot/kanagawa.nvim> | MIT, Copyright (c) 2021 Tommaso Laurenzi |
| `solarized-dark.toml`, `solarized-light.toml` | Solarized by Ethan Schoonover, <https://github.com/altercation/solarized>. Changed for Flux: Solarized Dark's bright black, its background in Solarized, to one that can be seen; Solarized Light's quiet text, to be read | MIT, Copyright (c) 2011 Ethan Schoonover |
| `one-dark.toml` | onedark.vim by Joshua Dick, <https://github.com/joshdick/onedark.vim>, and three side-panel colors worked out from Atom's One Dark UI, <https://github.com/atom/one-dark-ui>. Changed for Flux: bright black, to be seen, and six bright colors, to differ from the normal ones | MIT, Copyright (c) 2015 Joshua Dick; MIT, Copyright (c) 2014 GitHub Inc. |
| `ayu-mirage.toml` | ayu's Visual Studio Code port, <https://github.com/ayu-theme/vscode-ayu> (`ayu-mirage.json`) | MIT, Copyright (c) 2016 Ike Kurghinyan |

The license texts are in this folder: `LICENSE-APACHE-2.0.txt`,
`LICENSE-MIT-tokyo-night.txt`, `LICENSE-MIT-catppuccin.txt`. Each theme
file names its source in its first lines, and those lines are compiled
into Flux with the theme.

The values are rewritten into Flux's theme format; no file is copied.
The sixteen terminal colors, background, foreground and cursor come
from each source, and the `[ui]` colors are chosen from its named
colors. Where a theme changes a color of its source so that it can
be seen in Flux, its first lines say which and why.

`harbor.toml`, `lagoon.toml` and `outatime.toml` are Flux's own.
