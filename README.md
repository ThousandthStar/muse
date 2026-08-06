# muse

A simple, Unix-portable theme manager for tmux, neovim, and ghostty.

## Features

- **Lightweight** - Single binary, zero runtime dependencies (besides Rust)
- **Portable** - Works on any Unix system
- **Simple palette management** - Create and apply color themes
- **Color-by-color editing** - Tweak individual colors with live preview
- **Live repaint** - Open terminals update instantly, no restart
- **Built-in themes** - All Catppuccin variants included by default
- **Symlink-based** - Themes are symlinked to config directories (no duplication)

## Installation

```bash
./install.sh
```

This builds the release binary and installs it to `~/.local/bin/muse`.

Add to your PATH if needed:
```bash
export PATH="$HOME/.local/bin:$PATH"
```

## Usage

### List themes
```bash
muse list
```

Shows all available themes with a `✓` next to the active theme.

### Show current theme
```bash
muse current
```

### Show theme details
```bash
muse info              # current theme
muse info <theme-name>
```

Displays every color in the palette with a truecolor swatch.

### Edit the terminal theme, color by color

**Interactive** — walks the whole palette one color at a time:

```bash
muse edit                     # edit the current theme
muse edit --theme <name>      # edit a specific theme
```

```
Editing 'catppuccin-light' — color by color
  Enter a hex value (#rrggbb or #rgb) to change it
  Press Enter to keep, 'q' to save and quit

  ████ background             #eff1f5   > #1e1e2e
  ████ foreground             #4c4f69   >
  ████ cursor                 #dc8a78   > #f5e0dc
```

Each change is pushed to your terminal immediately, so you see the color
before committing to it. `Enter` keeps the current value, `q` saves and exits.

**One-shot** — set specific colors without prompts:

```bash
muse edit color1=#ff0000 background=#1e1e2e
muse edit --theme catppuccin-mocha accent=#f5c2e7
```

Shorthand hex works too (`#0f0` → `#00ff00`), and invalid values are rejected
before anything is written.

Editing the **active** theme regenerates all configs and repaints live
terminals. Editing an inactive one just saves it.

### Read a single color
```bash
muse get background
muse get --theme catppuccin-mocha color4
```

### Copy a theme before editing
```bash
muse copy catppuccin-mocha my-mocha
muse edit --theme my-mocha
```

Useful when you want to tweak a built-in without losing the original.

### Create a new theme
```bash
muse new <name> <colors>
```

Create a new theme with a color palette:

```bash
muse new dracula \
  background=#282a36 \
  foreground=#f8f8f2 \
  accent=#ff79c6 \
  cursor=#f8f8f2 \
  color0=#44475a \
  color1=#ff79c6 \
  color2=#50fa7b \
  color3=#f1fa8c \
  color4=#8be9fd \
  color5=#bd93f9 \
  color6=#a1efe4 \
  color7=#f8f8f2 \
  color8=#6272a4 \
  color9=#ff79c6 \
  color10=#50fa7b \
  color11=#f1fa8c \
  color12=#8be9fd \
  color13=#bd93f9 \
  color14=#a1efe4 \
  color15=#ffffff
```

Colors are stored as a TOML file in `~/.config/muse/themes/<name>/colors.toml`.

### Apply a theme
```bash
muse apply <theme-name>
```

Generates theme configs:
- `~/.config/muse/current/nvim.lua` - Neovim colorscheme
- `~/.config/muse/current/tmux.conf` - Tmux theme colors
- `~/.config/muse/current/ghostty.conf` - Ghostty palette
- `~/.config/muse/current/wallpaper.png` - Desktop wallpaper

Then it reloads what's already running:
- **Terminal** - repainted live via OSC escape sequences (no restart)
- **tmux** - `source-file`d automatically if a server is running
- **nvim** - picks up the new colors on next launch
- **Wallpaper** - updated via omarchy's wallpaper system (swaybg)

By default only the current terminal is repainted. To update every open
terminal at once:

```bash
muse apply catppuccin-mocha --all
muse edit --all
```

### How the terminal gets themed

Two mechanisms, one for now and one for later:

| Mechanism | Scope | When |
|-----------|-------|------|
| OSC escape sequences | Running terminals | Instantly on `apply`/`edit` |
| `current/ghostty.conf` | New terminals | Read by ghostty at startup |

The ghostty config in this repo already includes the generated file:

```
config-file = ?"~/.config/muse/current/ghostty.conf"
```

It is loaded last, so muse colors override the omarchy theme when a muse
theme is active. The `?` means "optional" — nothing breaks before your first
`muse apply`.

### Delete a theme
```bash
muse delete <theme-name>
```

(Cannot delete the currently active theme.)

## Default Themes

All Catppuccin variants are included by default:
- `catppuccin-latte` (Latte - light mode)
- `catppuccin-mocha` (Mocha - dark high contrast)
- `catppuccin-frappe` (Frappé - dark muted)
- `catppuccin-macchiato` (Macchiato - dark medium contrast)

## Adding Custom Themes

You can add your own themes by creating `.toml` files in `~/.local/share/muse/themes/`:

```bash
cat > ~/.local/share/muse/themes/my-theme.toml <<EOF
rosewater = "#dc8a78"
flamingo = "#dd7878"
pink = "#ea76cb"
# ... (see themes/README.md for full format)
EOF

muse apply my-theme
```

Theme files use the Catppuccin color naming scheme. See `themes/README.md` in the source for the complete format and color list.

## Color Palette Reference

Each theme uses the [Catppuccin](https://catppuccin.com/) color naming scheme:

**Core palette colors:**
- `rosewater`, `flamingo`, `pink`, `mauve`
- `red`, `maroon`, `peach`, `yellow`
- `green`, `teal`, `sky`, `sapphire`
- `blue`, `lavender`

**Text colors:**
- `text` - Main text color
- `subtext1`, `subtext0` - Dimmed text

**Overlay colors:**
- `overlay2`, `overlay1`, `overlay0` - UI overlays

**Surface colors:**
- `surface2`, `surface1`, `surface0` - UI surfaces

**Base backgrounds:**
- `base` - Main background
- `mantle` - Darker background
- `crust` - Darkest background

## Cross-Platform Support

**muse always uses `~/.config/muse/` on all platforms** (Linux, macOS, Windows).

This ensures:
- **Consistent paths** across different operating systems
- **Easy dotfile syncing** - same config paths work everywhere
- **Better integration** - all apps can reference the same location

On macOS, this means muse uses `~/.config/muse/` instead of the platform default `~/Library/Application Support/`, making it compatible with the nvim config and other dotfiles in this repo.

## Storage

Themes are stored in `~/.config/muse/themes/<name>/`:
```
~/.config/muse/
├── themes/
│   ├── catppuccin-light/
│   │   ├── colors.toml     # the palette (source of truth)
│   │   ├── nvim.lua        # generated on apply
│   │   ├── tmux.conf       # generated on apply
│   │   └── ghostty.conf    # generated on apply
│   ├── catppuccin-mocha/
│   │   └── colors.toml
│   └── ...
└── current -> themes/catppuccin-light/
```

The `current` symlink tracks the active theme.

## Supported Applications

| App | Generated file | Applied |
|-----|----------------|---------|
| Wallpaper | `~/.config/muse/current/wallpaper.png` | live (via omarchy/swaybg) |
| Neovim | `~/.config/muse/current/nvim.lua` | live (RPC re-source) |
| tmux | `~/.config/muse/current/tmux.conf` | live (auto `source-file`) |
| ghostty | `~/.config/muse/current/ghostty.conf` | live (OSC repaint) |
| pi | `~/.pi/agent/themes/muse.json` | live (pi hot-reloads the active theme) |
| daemon | `~/.config/daemon/config.toml` + reads `~/.config/muse/current/colors.toml` | auto (polls every 2s) |

### pi

muse writes a full 51-token pi theme named `muse` and selects it for you by
setting `"theme": "muse"` in `~/.pi/agent/settings.json`. Because the theme name
is always `muse`, later `muse apply` runs just rewrite that file and pi
hot-reloads it — no reselecting.

`settings.json` also holds unrelated config (provider, model, thinking level),
so muse parses and re-serializes it rather than overwriting, preserving both the
other keys and their original order. It writes through a temp file + rename so
an interrupted run can't truncate your settings, and if the file exists but
isn't valid JSON, muse warns and leaves it alone instead of clobbering it.

Tokens that aren't in the palette are derived from it: `muted`/`dim` blend the
foreground toward the background, and tool/message backgrounds are faint tints
of the background. That keeps the theme readable on light and dark palettes
alike instead of hardcoding grays.

### Neovim

`muse apply` finds running nvim instances via their RPC sockets
(`$XDG_RUNTIME_DIR/nvim.<pid>.<n>`, plus the legacy `/tmp/nvim*/0`) and
re-sources the generated colorscheme in each one — no restart needed.

It also raises `ColorScheme` explicitly, because setting highlight groups
directly doesn't fire that event, and plugins like lualine's `theme = "auto"`
rely on it to re-derive their colors.

Sockets from exited instances can linger, but connecting to one fails
immediately (`ECONNREFUSED`, ~5ms), so stale entries are skipped without
blocking.

### daemon

`muse apply` writes `~/.config/daemon/config.toml` to track the active theme.
The daemon reads `~/.config/muse/current/colors.toml` directly and polls for
changes every 2 seconds, so theme switches are picked up automatically without
restart. muse is authoritative: once muse has an active theme the daemon follows
it and never falls back to Omarchy, so it can't drift out of sync with the other
apps. Omarchy is only consulted on machines where muse isn't set up.

The daemon's chrome (sidebar, borders) uses the terminal's default background
color instead of parsing the palette's background RGB value. This ensures it
seamlessly integrates with ghostty's actual background rather than using a
hardcoded color that might not quite match.

For change detection the daemon watches **both** the `current` symlink and the
palette file, taking whichever is newer. Each alone is insufficient:
`muse apply` only repoints the symlink (and because muse writes its stock
palettes in one loop, two themes can carry byte-identical mtimes, so a switch is
invisible from the palette alone), while `muse edit` rewrites the palette
in place without touching the link.

### Wallpaper

muse generates a minimal wallpaper for each theme using the theme's background
and foreground colors. The text displayed on the wallpaper is read from
`~/.config/muse/wallpaper.txt`.

To customize your wallpaper text:
```bash
echo "YOUR CUSTOM TEXT" > ~/.config/muse/wallpaper.txt
muse apply <theme-name>
```

On omarchy systems, muse uses `omarchy theme bg set` to update the wallpaper.
It falls back to swaybg, swww, or hyprpaper on other Wayland compositors.

The wallpaper is regenerated every time you apply a theme, ensuring it always
matches your current color scheme.

## Roadmap

- [x] Config generation for nvim
- [x] Config generation for tmux
- [x] Config generation for ghostty
- [x] Color-by-color editing with live preview
- [x] pi theme generation
- [x] daemon integration
- [x] Wallpaper generation and live updates
- [ ] Import from popular theme sources

## License

MIT
