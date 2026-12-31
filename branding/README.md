# The Veincast brand

A V made of paper ribbons, all in blood red.

- `source.png`: the art, made with Codex's image generator, with the background already cut out. It is blue with a red fold; `generate.py` changes the colors.
- `generate.py`: writes `icon/`, `logo.svg` and `logo-dark.svg`. With a folder as an argument, it also draws the icon in the colors of the installed Omarchy themes.
- `wordmark.txt`: the name as curves, in the Gabarito typeface (OFL license).

## Sizes

- **48 px or more**: the art (`icon/veincast-*.png`).
- **16 to 32 px, and the project icon in Sheltie**: the flat shapes (`icon/veincast-small.svg`).
- **Omarchy theme**: `icon/veincast.svg.tpl`. Not installed yet: it goes in `~/.config/omarchy/icons/papercraft/`, with the name of the app's `.desktop` file.
