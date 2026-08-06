# Muse Default Themes

This directory contains the default themes bundled with muse. During installation, these `.toml` files are copied to `~/.local/share/muse/themes/`.

## Adding Your Own Themes

You can add custom themes in two ways:

### 1. Add to bundled themes (requires reinstall)
Create a new `.toml` file in this directory with your theme colors, then run `./install.sh` again.

### 2. Add directly to the share directory (no reinstall needed)
Create a `.toml` file in `~/.local/share/muse/themes/` and it will be available immediately.

## Theme File Format

Each theme is a TOML file with Catppuccin color names:

```toml
# Core palette colors
rosewater = "#dc8a78"
flamingo = "#dd7878"
pink = "#ea76cb"
mauve = "#8839ef"
red = "#d20f39"
maroon = "#e64553"
peach = "#fe640b"
yellow = "#df8e1d"
green = "#40a02b"
teal = "#179299"
sky = "#04a5e5"
sapphire = "#209fb5"
blue = "#1e66f5"
lavender = "#7287fd"

# Text colors
text = "#4c4f69"
subtext1 = "#5c5f77"
subtext0 = "#6c6f85"

# Overlay colors
overlay2 = "#7c7f93"
overlay1 = "#8c8fa1"
overlay0 = "#9ca0b0"

# Surface colors
surface2 = "#acb0be"
surface1 = "#bcc0cc"
surface0 = "#ccd0da"

# Base backgrounds
base = "#eff1f5"
mantle = "#e6e9ef"
crust = "#dce0e8"
```

The filename (without `.toml`) becomes the theme name shown in `muse list`.

## Included Themes

- **catppuccin-latte.toml** - Light theme
- **catppuccin-frappe.toml** - Dark muted theme
- **catppuccin-macchiato.toml** - Dark medium contrast theme
- **catppuccin-mocha.toml** - Dark high contrast theme

All themes use the official [Catppuccin](https://catppuccin.com/) color palette.
