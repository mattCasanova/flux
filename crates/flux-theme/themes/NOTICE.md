# Credits for the built-in themes

The color values in these files come from the projects below. Flux's
own code is MIT licensed; these palettes keep their authors' terms.

| Theme files | Source | License |
|---|---|---|
| `tokyo-night-neon.toml` | Flux's own variation on Tokyo Night Storm (purple text, pink accents), after Tokyo Night by Enkia, <https://github.com/enkia/tokyo-night-vscode-theme> | MIT, Copyright (c) 2018-present Enkia |
| `tokyo-night-storm.toml` | Flux's long-standing variant of Tokyo Night Storm, after Tokyo Night by Enkia, <https://github.com/enkia/tokyo-night-vscode-theme> | MIT, Copyright (c) 2018-present Enkia |
| `tokyo-night.toml`, `tokyo-night-day.toml` | `extras/alacritty` in tokyonight.nvim by Folke Lemaitre, <https://github.com/folke/tokyonight.nvim>. Changed for Flux: rewritten into Flux's theme format; three tints mixed from its colors, for what it has no color for; in Tokyo Night Day, the text of a header and of the notice, and the blue of a folder in a menu, darkened to be read | Apache License 2.0 |
| `catppuccin-mocha.toml`, `catppuccin-macchiato.toml`, `catppuccin-frappe.toml`, `catppuccin-latte.toml` | The official palette, <https://github.com/catppuccin/palette> (`palette.json`). Changed for Flux: three tints mixed from its colors, for what it has no color for; in Frappé and Latte, the text of the notice and of a failed header, to be read; Latte's footer buttons, yellow darkened to be seen | MIT, Copyright (c) 2021 Catppuccin |
| `gruvbox-dark.toml` | gruvbox by morhetz, <https://github.com/morhetz/gruvbox> (`colors/gruvbox.vim`) | MIT/X11, as its README says |
| `nord.toml` | Nord by Sven Greb, <https://github.com/nordtheme> (`alacritty`, `visual-studio-code`). Changed for Flux: five bright colors, lightened to differ from the normal ones; the notice, light text on a stronger red, to be read | MIT, Copyright (c) 2016-present Sven Greb |
| `dracula.toml` | Dracula, <https://draculatheme.com> (`dracula/alacritty`, `dracula/visual-studio-code`) | MIT, Copyright (c) 2018 Dracula Theme (`alacritty`), 2016 (`visual-studio-code`) |
| `rose-pine.toml` | Rosé Pine, <https://rosepinetheme.com> (`rose-pine/alacritty`, `rose-pine/palette`). Changed for Flux: the bright colors but bright black, to differ from the normal ones (bright green is the Moon variant's pine; the rest are lightened) | MIT, Copyright (c) Rosé Pine |
| `everforest-dark.toml` | Everforest by sainnhe, <https://github.com/sainnhe/everforest>. Changed for Flux: the bright colors, to differ from the normal ones | MIT, Copyright (c) 2019 sainnhe |
| `kanagawa.toml` | kanagawa.nvim by Tommaso Laurenzi, <https://github.com/rebelot/kanagawa.nvim> | MIT, Copyright (c) 2021 Tommaso Laurenzi |
| `solarized-dark.toml`, `solarized-light.toml` | Solarized by Ethan Schoonover, <https://github.com/altercation/solarized>. Changed for Flux: Solarized Dark's bright black, its background in Solarized, to one that can be seen; Solarized Dark's notice, light text on a stronger red, to be read; Solarized Light's quiet text, to be read, and its footer buttons, yellow a step darker to be seen | MIT, Copyright (c) 2011 Ethan Schoonover |
| `one-dark.toml` | onedark.vim by Joshua Dick, <https://github.com/joshdick/onedark.vim>, and three side-panel colors worked out from Atom's One Dark UI, <https://github.com/atom/one-dark-ui>. Changed for Flux: bright black, to be seen, and six bright colors, to differ from the normal ones | MIT, Copyright (c) 2015 Joshua Dick; MIT, Copyright (c) 2014 GitHub Inc. |
| `ayu-mirage.toml` | ayu's Visual Studio Code port, <https://github.com/ayu-theme/vscode-ayu> (`ayu-mirage.json`) | MIT, Copyright (c) 2016 Ike Kurghinyan |
| `command-prompt.toml` | Windows Terminal's Campbell scheme, <https://github.com/microsoft/terminal>: the sixteen colors, background and foreground. The cursor (Campbell's bright white) and the chrome are Flux's: chosen for it, or worked out by Flux's rules for a color a theme leaves out | MIT, Copyright (c) Microsoft Corporation |

The license texts are in this folder: `LICENSE-APACHE-2.0.txt`,
`LICENSE-MIT-tokyo-night.txt`, `LICENSE-MIT-catppuccin.txt`. Each theme
file names its source in its first lines, and those lines are compiled
into Flux with the theme.

The values are rewritten into Flux's theme format; no file is copied.
The sixteen terminal colors, background, foreground and cursor come
from each source, and the `[ui]` colors are its named colors, some
drawn see-through (the selection, search, the scrollbar) at the
source's strength where it gives one, else at Flux's. Where a source
has no color for the ground of the failed header or of the notice,
that ground is a mix Flux made of the source's red and one of its
backgrounds. Bold text that a program gave no color is in one of the
theme's own colors, picked to stand apart from its text and never its
accent; the line above `bold_text` says which. A
theme's first lines name each such mix, with its two
colors and their shares; each color the source gives see-through that
Flux lays over a surface to draw it solid; and each color Flux changed
so that it can be seen, and why.

`harbor.toml`, `lagoon.toml` and `outatime.toml` are Flux's own. So
are these twelve, each after what its line says:

- `miami.toml`: dusk over the beach: a plum and magenta sky, hot pink for the accent, a yellow sun, palm green, sky blue and pool aqua.
- `miami-sunset.toml`: the sun going down behind the grid: a deep purple sky, orange for the accent, sun yellow, cream text.
- `hoverboard.toml`: the board, colors taken from a photo of it: its pink a step deeper so white reads, its yellow, its lime, and the green of the foot pad.
- `hoverboard-bright.toml`: the board at full strength: its true pink for the ground, dark text on it, yellow and green for the chrome; its cursor a step darker than the foot pad's green, to be seen on the pink.
- `stardate.toml`: after Star Trek: a starship's console: black glass, orange, peach, lilac and blue-violet panels.
- `obsidian-order.toml`: after Star Trek: Deep Space Nine: the station's displays, colors taken from a picture of them: aqua, yellow, mauve and lilac panels on black.
- `mako-soldier.toml`: after Final Fantasy VII: the uniform's indigo, the sword's steel for the text, blond for the accent, the glow of mako in the cursor and in bold text, and the five materia colors as the text colors.
- `grand-line.toml`: Harbor reworked after One Piece: deep sea, a sail-cream text, the straw hat's yellow and the red vest.
- `bebop.toml`: after Cowboy Bebop: the title card's yellow, red and blue on deep space, paper-white text.
- `matrix.toml`: green phosphor on black; every color leans green but red, kept for what failed.
- `powershell.toml`: the blue Windows PowerShell console: near-white text on its deep blue, yellow for the accent as its commands are. Five of its colors are from Windows Terminal's Campbell Powershell scheme, <https://github.com/microsoft/terminal> (MIT, Copyright (c) Microsoft Corporation): the background `#012456`, black `#0c0c0c` and white `#cccccc`, in the same places, and `#f9f1a5` and `#61d6d6`, in others. The rest are Flux's.
- `aubergine.toml`: the Linux desktop terminal of the 2010s: white on deep aubergine, the sixteen colors of the Tango Desktop Project's palette, orange for the accent.
