use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

/// Every color a theme understands, in edit/display order.
/// Based on the Catppuccin color palette.
const COLOR_KEYS: &[&str] = &[
    // Base colors
    "rosewater",
    "flamingo",
    "pink",
    "mauve",
    "red",
    "maroon",
    "peach",
    "yellow",
    "green",
    "teal",
    "sky",
    "sapphire",
    "blue",
    "lavender",
    // Text colors
    "text",
    "subtext1",
    "subtext0",
    // Overlay colors
    "overlay2",
    "overlay1",
    "overlay0",
    // Surface colors
    "surface2",
    "surface1",
    "surface0",
    // Base backgrounds
    "base",
    "mantle",
    "crust",
];

#[derive(Parser)]
#[command(name = "muse")]
#[command(about = "A simple theme manager", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new theme with a color palette
    #[command(alias = "create")]
    New {
        /// Theme name
        name: String,
        /// Color definitions (e.g., background=#1e1e2e foreground=#cdd6f4)
        colors: Vec<String>,
    },

    /// List all available themes
    #[command(alias = "ls")]
    List,

    /// Show the currently active theme
    Current,

    /// Apply a theme (create symlinks)
    #[command(alias = "set")]
    Apply {
        name: String,

        /// Repaint every open terminal, not just this one
        #[arg(short, long)]
        all: bool,
    },

    /// Show theme palette details
    Info { name: Option<String> },

    /// Edit theme colors one at a time (interactive when no colors given)
    #[command(alias = "e")]
    Edit {
        /// Colors to change, e.g. `color1=#ff0000 background=#111`
        colors: Vec<String>,

        /// Theme to edit (defaults to the current theme)
        #[arg(short, long)]
        theme: Option<String>,

        /// Repaint every open terminal, not just this one
        #[arg(short, long)]
        all: bool,
    },

    /// Print a single color value
    Get {
        /// Color key, e.g. `background` or `color4`
        key: String,

        /// Theme to read (defaults to the current theme)
        #[arg(short, long)]
        theme: Option<String>,
    },

    /// Copy a theme under a new name (handy before editing a built-in)
    #[command(alias = "cp")]
    Copy { source: String, dest: String },

    /// Delete a theme
    #[command(alias = "rm")]
    Delete { name: String },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct Theme {
    #[serde(flatten)]
    colors: BTreeMap<String, String>,
}

fn get_muse_dir() -> Result<PathBuf> {
    let home = dirs::home_dir()
        .ok_or_else(|| anyhow!("Could not determine home directory"))?;
    Ok(home.join(".config/muse"))
}

fn get_themes_dir() -> Result<PathBuf> {
    Ok(get_muse_dir()?.join("themes"))
}

fn get_current_link() -> Result<PathBuf> {
    Ok(get_muse_dir()?.join("current"))
}

fn ensure_dirs() -> Result<()> {
    let themes_dir = get_themes_dir()?;
    fs::create_dir_all(&themes_dir)?;
    ensure_wallpaper_text()?;
    Ok(())
}

fn init_default_themes() -> Result<()> {
    let themes_dir = get_themes_dir()?;

    // Only init if catppuccin-latte doesn't exist
    if themes_dir.join("catppuccin-latte").exists() {
        return Ok(());
    }

    // Load default themes from bundled theme files
    let bundled_themes_dir = get_bundled_themes_dir()?;

    if bundled_themes_dir.exists() {
        for entry in fs::read_dir(&bundled_themes_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                let theme_name = path.file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or_else(|| anyhow!("Invalid theme filename"))?;

                let content = fs::read_to_string(&path)?;
                let theme: Theme = toml::from_str(&content)?;
                write_theme(theme_name, &theme)?;
            }
        }
    }

    // Set catppuccin-latte as default
    if !get_current_link()?.exists() {
        update_current_link("catppuccin-latte")?;
    }

    Ok(())
}

fn get_bundled_themes_dir() -> Result<PathBuf> {
    // First try relative to the executable (for installed version)
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let bundled = exe_dir.join("../share/muse/themes");
            if bundled.exists() {
                return Ok(bundled);
            }
        }
    }

    // Fallback to source directory (for development)
    let cwd = std::env::current_dir()?;
    Ok(cwd.join("themes"))
}

fn write_theme(name: &str, theme: &Theme) -> Result<()> {
    let themes_dir = get_themes_dir()?;
    let theme_dir = themes_dir.join(name);
    fs::create_dir_all(&theme_dir)?;

    let colors_path = theme_dir.join("colors.toml");
    let toml_str = toml::to_string_pretty(&theme)?;
    fs::write(colors_path, toml_str)?;

    Ok(())
}

fn read_theme(name: &str) -> Result<Theme> {
    let themes_dir = get_themes_dir()?;
    let colors_path = themes_dir.join(name).join("colors.toml");

    if !colors_path.exists() {
        return Err(anyhow!("Theme '{}' not found", name));
    }

    let content = fs::read_to_string(&colors_path)?;
    let theme: Theme = toml::from_str(&content)?;

    Ok(theme)
}

/// Validate + normalize a color into `#rrggbb` form. Accepts `#rgb`, `rgb`,
/// `#RRGGBB` and `RRGGBB`.
fn normalize_hex(value: &str) -> Result<String> {
    let raw = value.trim();
    let hex = raw.strip_prefix('#').unwrap_or(raw);

    let hex = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_string(),
        _ => {
            return Err(anyhow!(
                "Invalid color '{}': expected #rgb or #rrggbb",
                raw
            ))
        }
    };

    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(anyhow!("Invalid color '{}': not a hex value", raw));
    }

    Ok(format!("#{}", hex.to_lowercase()))
}

fn hex_to_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let normalized = normalize_hex(hex).ok()?;
    let h = normalized.trim_start_matches('#');
    Some((
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ))
}

/// Mix `amount` of `other` into `base` (0.0 = all base, 1.0 = all other).
///
/// Used to derive muted text and tinted backgrounds from the palette instead of
/// hardcoding them, so the result adapts to both light and dark themes.
fn blend(base: &str, other: &str, amount: f32) -> String {
    let (Some((r1, g1, b1)), Some((r2, g2, b2))) = (hex_to_rgb(base), hex_to_rgb(other)) else {
        return base.to_string();
    };
    let a = amount.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 * (1.0 - a) + y as f32 * a).round() as u8 };
    format!("#{:02x}{:02x}{:02x}", mix(r1, r2), mix(g1, g2), mix(b1, b2))
}

/// A truecolor block so you can *see* the color in the terminal.
fn swatch(hex: &str) -> String {
    match hex_to_rgb(hex) {
        Some((r, g, b)) => format!("\x1b[48;2;{};{};{}m    \x1b[0m", r, g, b),
        None => "    ".to_string(),
    }
}

/// Theme keys in canonical order, with any custom keys appended.
fn ordered_keys(theme: &Theme) -> Vec<String> {
    let mut keys: Vec<String> = COLOR_KEYS.iter().map(|k| k.to_string()).collect();
    for key in theme.colors.keys() {
        if !COLOR_KEYS.contains(&key.as_str()) {
            keys.push(key.clone());
        }
    }
    keys
}

fn parse_color_args(colors: &[String]) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();

    for color_arg in colors {
        if let Some((key, value)) = color_arg.split_once('=') {
            map.insert(key.trim().to_string(), normalize_hex(value)?);
        } else {
            return Err(anyhow!("Invalid color format: '{}'. Use key=value", color_arg));
        }
    }

    Ok(map)
}

fn cmd_new(name: String, colors: Vec<String>) -> Result<()> {
    ensure_dirs()?;

    let themes_dir = get_themes_dir()?;
    let theme_dir = themes_dir.join(&name);

    if theme_dir.exists() {
        return Err(anyhow!("Theme '{}' already exists", name));
    }

    let color_map = parse_color_args(&colors)?;

    if color_map.is_empty() {
        return Err(anyhow!(
            "No colors provided. Usage: muse new <name> background=#... foreground=#..."
        ));
    }

    let theme = Theme { colors: color_map };
    write_theme(&name, &theme)?;

    println!("✓ Created theme '{}'", name);
    Ok(())
}

fn cmd_list() -> Result<()> {
    ensure_dirs()?;
    init_default_themes()?;

    let themes_dir = get_themes_dir()?;
    let current = get_current_theme()?;

    let mut themes: Vec<_> = fs::read_dir(&themes_dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            if path.is_dir() {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect();

    themes.sort();

    if themes.is_empty() {
        println!("No themes found");
        return Ok(());
    }

    for theme in themes {
        let marker = if theme == current { "✓" } else { " " };
        println!("{} {}", marker, theme);
    }

    Ok(())
}

fn cmd_current() -> Result<()> {
    let current = get_current_theme()?;
    println!("{}", current);
    Ok(())
}

fn get_current_theme() -> Result<String> {
    let link = get_current_link()?;

    if !link.exists() {
        return Ok("(none)".to_string());
    }

    let target = fs::read_link(&link)?;
    let name = target
        .file_name()
        .ok_or_else(|| anyhow!("Invalid current link"))?
        .to_string_lossy()
        .to_string();

    Ok(name)
}

fn update_current_link(name: &str) -> Result<()> {
    let themes_dir = get_themes_dir()?;
    let theme_path = themes_dir.join(name);

    if !theme_path.exists() {
        return Err(anyhow!("Theme '{}' not found", name));
    }

    let link = get_current_link()?;

    // Remove old link if it exists
    if link.exists() || link.is_symlink() {
        fs::remove_file(&link)?;
    }

    #[cfg(unix)]
    std::os::unix::fs::symlink(&theme_path, &link)?;

    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&theme_path, &link)?;

    Ok(())
}

fn generate_nvim_config(theme: &Theme) -> Result<()> {
    let current_dir = get_current_link()?;
    let nvim_path = current_dir.join("nvim.lua");

    let get = |key: &str| theme.colors.get(key).map(|s| s.as_str());

    // Background/foreground: Catppuccin names with legacy fallbacks
    let bg      = get("base")      .or_else(|| get("background")) .unwrap_or("#1e1e2e");
    let fg      = get("text")      .or_else(|| get("foreground")) .unwrap_or("#cdd6f4");
    let accent  = get("blue")      .or_else(|| get("accent"))     .unwrap_or("#89b4fa");
    let cursor  = get("rosewater") .or_else(|| get("cursor"))     .unwrap_or("#f5e0dc");

    // Semantic roles mapped to Catppuccin names
    let surface = get("surface1") .or_else(|| get("color0"))  .unwrap_or("#45475a");
    let red     = get("red")      .or_else(|| get("color1"))  .unwrap_or("#f38ba8");
    let green   = get("green")    .or_else(|| get("color2"))  .unwrap_or("#a6e3a1");
    let yellow  = get("yellow")   .or_else(|| get("color3"))  .unwrap_or("#f9e2af");
    let blue    = get("blue")     .or_else(|| get("color4"))  .unwrap_or("#89b4fa");
    let pink    = get("pink")     .or_else(|| get("color5"))  .unwrap_or("#f5c2e7");
    let teal    = get("teal")     .or_else(|| get("color6"))  .unwrap_or("#94e2d5");
    let subtext = get("subtext1") .or_else(|| get("color7"))  .unwrap_or("#bac2de");
    let overlay = get("overlay1") .or_else(|| get("color8"))  .unwrap_or("#7f849c");

    // Terminal colors (color0-15 keys, for :terminal inside nvim)
    let term: Vec<&str> = (0..16).map(|i| {
        let key = format!("color{}", i);
        // BTreeMap doesn't let us hold a temporary String as a key for .get(),
        // so look it up by iterating — themes have at most ~40 keys, so fine.
        theme.colors.iter()
            .find(|(k, _)| k.as_str() == key.as_str())
            .map(|(_, v)| v.as_str())
            .unwrap_or(if i < 8 { "#45475a" } else { "#585b70" })
    }).collect();

    // Detect light vs dark from base luminance so latte gets 'light'
    let bg_mode = if is_light(bg) { "light" } else { "dark" };

    let nvim_lua = format!(r#"-- Generated by muse
-- Do not edit manually - changes will be overwritten

vim.cmd('highlight clear')
if vim.fn.exists('syntax_on') then
  vim.cmd('syntax reset')
end

vim.o.background = '{bg_mode}'
vim.g.colors_name = 'muse'

-- Terminal colors (for :terminal buffers)
vim.g.terminal_color_0  = "{c0}"
vim.g.terminal_color_1  = "{c1}"
vim.g.terminal_color_2  = "{c2}"
vim.g.terminal_color_3  = "{c3}"
vim.g.terminal_color_4  = "{c4}"
vim.g.terminal_color_5  = "{c5}"
vim.g.terminal_color_6  = "{c6}"
vim.g.terminal_color_7  = "{c7}"
vim.g.terminal_color_8  = "{c8}"
vim.g.terminal_color_9  = "{c9}"
vim.g.terminal_color_10 = "{c10}"
vim.g.terminal_color_11 = "{c11}"
vim.g.terminal_color_12 = "{c12}"
vim.g.terminal_color_13 = "{c13}"
vim.g.terminal_color_14 = "{c14}"
vim.g.terminal_color_15 = "{c15}"

-- Palette
local bg      = "{bg}"
local fg      = "{fg}"
local accent  = "{accent}"
local cursor  = "{cursor}"
local surface = "{surface}"   -- surface1: cursor line, visual, pmenu bg
local overlay = "{overlay}"   -- overlay1: comments, line numbers, dim chrome
local red     = "{red}"
local green   = "{green}"
local yellow  = "{yellow}"
local blue    = "{blue}"
local pink    = "{pink}"
local teal    = "{teal}"
local subtext = "{subtext}"   -- subtext1: delimiters, inactive tabs

-- Editor
vim.api.nvim_set_hl(0, 'Normal',        {{ fg = fg,      bg = bg }})
vim.api.nvim_set_hl(0, 'NormalFloat',   {{ fg = fg,      bg = bg }})
vim.api.nvim_set_hl(0, 'Cursor',        {{ fg = bg,      bg = cursor }})
vim.api.nvim_set_hl(0, 'CursorLine',    {{ bg = surface }})
vim.api.nvim_set_hl(0, 'CursorLineNr',  {{ fg = accent,  bold = true }})
vim.api.nvim_set_hl(0, 'LineNr',        {{ fg = overlay }})
vim.api.nvim_set_hl(0, 'Visual',        {{ bg = surface }})
vim.api.nvim_set_hl(0, 'Search',        {{ fg = bg,      bg = yellow }})
vim.api.nvim_set_hl(0, 'IncSearch',     {{ fg = bg,      bg = accent }})
vim.api.nvim_set_hl(0, 'StatusLine',    {{ fg = fg,      bg = surface }})
vim.api.nvim_set_hl(0, 'StatusLineNC',  {{ fg = overlay, bg = surface }})
vim.api.nvim_set_hl(0, 'VertSplit',     {{ fg = surface }})
vim.api.nvim_set_hl(0, 'Pmenu',         {{ fg = fg,      bg = surface }})
vim.api.nvim_set_hl(0, 'PmenuSel',      {{ fg = bg,      bg = accent }})
vim.api.nvim_set_hl(0, 'PmenuSbar',     {{ bg = surface }})
vim.api.nvim_set_hl(0, 'PmenuThumb',    {{ bg = overlay }})

-- Syntax
vim.api.nvim_set_hl(0, 'Comment',      {{ fg = overlay,  italic = true }})
vim.api.nvim_set_hl(0, 'Constant',     {{ fg = yellow }})
vim.api.nvim_set_hl(0, 'String',       {{ fg = green }})
vim.api.nvim_set_hl(0, 'Character',    {{ fg = green }})
vim.api.nvim_set_hl(0, 'Number',       {{ fg = yellow }})
vim.api.nvim_set_hl(0, 'Boolean',      {{ fg = yellow }})
vim.api.nvim_set_hl(0, 'Float',        {{ fg = yellow }})
vim.api.nvim_set_hl(0, 'Identifier',   {{ fg = fg }})
vim.api.nvim_set_hl(0, 'Function',     {{ fg = accent }})
vim.api.nvim_set_hl(0, 'Statement',    {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Conditional',  {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Repeat',       {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Label',        {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Operator',     {{ fg = teal }})
vim.api.nvim_set_hl(0, 'Keyword',      {{ fg = red }})
vim.api.nvim_set_hl(0, 'Exception',    {{ fg = red }})
vim.api.nvim_set_hl(0, 'PreProc',      {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Include',      {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Define',       {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Macro',        {{ fg = pink }})
vim.api.nvim_set_hl(0, 'Type',         {{ fg = blue }})
vim.api.nvim_set_hl(0, 'StorageClass', {{ fg = blue }})
vim.api.nvim_set_hl(0, 'Structure',    {{ fg = blue }})
vim.api.nvim_set_hl(0, 'Typedef',      {{ fg = blue }})
vim.api.nvim_set_hl(0, 'Special',      {{ fg = teal }})
vim.api.nvim_set_hl(0, 'SpecialChar',  {{ fg = teal }})
vim.api.nvim_set_hl(0, 'Delimiter',    {{ fg = subtext }})
vim.api.nvim_set_hl(0, 'Error',        {{ fg = red,    bold = true }})
vim.api.nvim_set_hl(0, 'Todo',         {{ fg = yellow, bold = true }})

-- Treesitter
vim.api.nvim_set_hl(0, '@variable',         {{ fg = fg }})
vim.api.nvim_set_hl(0, '@variable.builtin', {{ fg = red }})
vim.api.nvim_set_hl(0, '@function',         {{ fg = accent }})
vim.api.nvim_set_hl(0, '@function.builtin', {{ fg = accent }})
vim.api.nvim_set_hl(0, '@keyword',          {{ fg = red }})
vim.api.nvim_set_hl(0, '@string',           {{ fg = green }})
vim.api.nvim_set_hl(0, '@number',           {{ fg = yellow }})
vim.api.nvim_set_hl(0, '@boolean',          {{ fg = yellow }})
vim.api.nvim_set_hl(0, '@comment',          {{ fg = overlay, italic = true }})
vim.api.nvim_set_hl(0, '@type',             {{ fg = blue }})
vim.api.nvim_set_hl(0, '@property',         {{ fg = fg }})
vim.api.nvim_set_hl(0, '@parameter',        {{ fg = fg }})

-- Directory / File icons
vim.api.nvim_set_hl(0, 'Directory', {{ fg = accent, bold = true }})

-- Telescope
vim.api.nvim_set_hl(0, 'TelescopeBorder',        {{ fg = surface }})
vim.api.nvim_set_hl(0, 'TelescopePromptBorder',  {{ fg = accent }})
vim.api.nvim_set_hl(0, 'TelescopeResultsBorder', {{ fg = surface }})
vim.api.nvim_set_hl(0, 'TelescopePreviewBorder', {{ fg = surface }})
vim.api.nvim_set_hl(0, 'TelescopeSelection',     {{ fg = accent, bg = surface, bold = true }})
vim.api.nvim_set_hl(0, 'TelescopeMatching',      {{ fg = yellow, bold = true }})
vim.api.nvim_set_hl(0, 'TelescopePromptPrefix',  {{ fg = accent }})

-- Bufferline / Tabs
vim.api.nvim_set_hl(0, 'BufferLineIndicatorSelected', {{ fg = accent }})
vim.api.nvim_set_hl(0, 'BufferLineFill',              {{ bg = bg }})
vim.api.nvim_set_hl(0, 'BufferLineBackground',        {{ fg = overlay, bg = bg }})
vim.api.nvim_set_hl(0, 'BufferLineBufferSelected',    {{ fg = accent,  bold = true }})
vim.api.nvim_set_hl(0, 'BufferLineTab',               {{ fg = subtext, bg = bg }})
vim.api.nvim_set_hl(0, 'BufferLineTabSelected',       {{ fg = accent,  bg = bg, bold = true }})

-- Git signs
vim.api.nvim_set_hl(0, 'GitSignsAdd',    {{ fg = green }})
vim.api.nvim_set_hl(0, 'GitSignsChange', {{ fg = yellow }})
vim.api.nvim_set_hl(0, 'GitSignsDelete', {{ fg = red }})
vim.api.nvim_set_hl(0, 'DiffAdd',        {{ bg = green,  fg = bg }})
vim.api.nvim_set_hl(0, 'DiffChange',     {{ bg = yellow, fg = bg }})
vim.api.nvim_set_hl(0, 'DiffDelete',     {{ bg = red,    fg = bg }})
vim.api.nvim_set_hl(0, 'DiffText',       {{ bg = blue,   fg = bg, bold = true }})
"#,
        bg_mode = bg_mode,
        c0 = term[0], c1 = term[1], c2 = term[2],   c3 = term[3],
        c4 = term[4], c5 = term[5], c6 = term[6],   c7 = term[7],
        c8 = term[8], c9 = term[9], c10 = term[10], c11 = term[11],
        c12 = term[12], c13 = term[13], c14 = term[14], c15 = term[15],
        bg = bg, fg = fg, accent = accent, cursor = cursor,
        surface = surface, overlay = overlay,
        red = red, green = green, yellow = yellow,
        blue = blue, pink = pink, teal = teal, subtext = subtext,
    );

    fs::write(&nvim_path, nvim_lua)?;

    Ok(())
}

/// Returns true if a hex color is perceptually light (luminance > 0.5).
fn is_light(hex: &str) -> bool {
    let Some((r, g, b)) = hex_to_rgb(hex) else { return false };
    // Relative luminance (sRGB, approximate)
    let lum = 0.2126 * (r as f32 / 255.0)
            + 0.7152 * (g as f32 / 255.0)
            + 0.0722 * (b as f32 / 255.0);
    lum > 0.5
}

fn generate_tmux_config(theme: &Theme) -> Result<()> {
    let current_dir = get_current_link()?;
    let tmux_path = current_dir.join("tmux.conf");

    let accent = theme.colors.get("accent").map(|s| s.as_str()).unwrap_or("#89b4fa");
    let bg = theme.colors.get("background").map(|s| s.as_str()).unwrap_or("#1e1e2e");
    let color8 = theme.colors.get("color8").map(|s| s.as_str()).unwrap_or("#585b70");

    let tmux_conf = format!("# Generated by muse\n\
# Do not edit manually - changes will be overwritten\n\
\n\
# Theme colors from muse\n\
set -g status-style \"bg=default,fg=default\"\n\
set -g status-left \"#[fg={},bg={},bold] #S #[bg=default] \"\n\
set -g status-right \"#[fg={}]#{{?pane_in_mode,COPY ,}}#{{?client_prefix,PREFIX ,}}#{{?window_zoomed_flag,ZOOM ,}}#[fg={}]#h \"\n\
set -g window-status-format \"#[fg={}] #I:#W \"\n\
set -g window-status-current-format \"#[fg={},bold] #I:#W \"\n\
set -g pane-border-style \"fg={}\"\n\
set -g pane-active-border-style \"fg={}\"\n\
set -g message-style \"bg=default,fg={}\"\n\
set -g message-command-style \"bg=default,fg={}\"\n\
set -g mode-style \"bg={},fg={}\"\n\
setw -g clock-mode-colour \"{}\"\n",
        bg, accent,      // status-left: bg text on accent background
        accent,          // status-right prefix
        color8,          // status-right hostname
        color8,          // window-status (inactive)
        accent,          // window-status-current (active)
        color8,          // pane-border (inactive)
        accent,          // pane-active-border
        accent,          // message-style
        accent,          // message-command-style
        accent, bg,      // mode-style (copy mode)
        accent,          // clock-mode-colour
    );

    fs::write(&tmux_path, tmux_conf)?;

    Ok(())
}

fn color_or(theme: &Theme, key: &str, fallback: &str) -> String {
    theme
        .colors
        .get(key)
        .map(|s| s.as_str())
        .unwrap_or(fallback)
        .to_string()
}

fn generate_ghostty_config(theme: &Theme) -> Result<()> {
    let current_dir = get_current_link()?;
    let ghostty_path = current_dir.join("ghostty.conf");

    let bg = color_or(theme, "background", "#1e1e2e");
    let fg = color_or(theme, "foreground", "#cdd6f4");
    let cursor = color_or(theme, "cursor", &fg);
    let sel_bg = color_or(theme, "selection_background", &cursor);
    let sel_fg = color_or(theme, "selection_foreground", &bg);

    let mut out = String::from(
        "# Generated by muse\n\
         # Do not edit manually - changes will be overwritten\n\
         # Edit with: muse edit\n\n",
    );

    out.push_str(&format!("background = {}\n", bg));
    out.push_str(&format!("foreground = {}\n", fg));
    out.push_str(&format!("cursor-color = {}\n", cursor));
    out.push_str(&format!("selection-background = {}\n", sel_bg));
    out.push_str(&format!("selection-foreground = {}\n", sel_fg));
    out.push('\n');

    for i in 0..16 {
        let default_color = if i < 8 { "#45475a" } else { "#585b70" };
        let color = color_or(theme, &format!("color{}", i), default_color);
        out.push_str(&format!("palette = {}={}\n", i, color));
    }

    fs::write(&ghostty_path, out)?;

    Ok(())
}

/// Build pi's theme JSON (51 required tokens) from the palette.
///
/// Written to `~/.pi/agent/themes/muse.json` under the fixed name "muse" so a
/// user selects it once; pi hot-reloads the active theme file, so later
/// `muse apply` runs restyle a running pi without reselecting anything.
fn generate_pi_config(theme: &Theme) -> Result<()> {
    let bg = color_or(theme, "background", "#1e1e2e");
    let fg = color_or(theme, "foreground", "#cdd6f4");
    let accent = color_or(theme, "accent", "#89b4fa");
    let c1 = color_or(theme, "color1", "#f38ba8"); // red
    let c2 = color_or(theme, "color2", "#a6e3a1"); // green
    let c3 = color_or(theme, "color3", "#f9e2af"); // yellow
    let c4 = color_or(theme, "color4", "#89b4fa"); // blue
    let c5 = color_or(theme, "color5", "#f5c2e7"); // magenta
    let c6 = color_or(theme, "color6", "#94e2d5"); // cyan

    // Pull the foreground toward the background rather than picking a fixed
    // gray, so these stay readable on light and dark palettes alike.
    let muted = blend(&fg, &bg, 0.35);
    let dim = blend(&fg, &bg, 0.55);
    let border = blend(&bg, &fg, 0.25);
    let message_bg = blend(&bg, &fg, 0.06);

    let colors: Vec<(&str, String)> = vec![
        // Core UI
        ("accent", accent.clone()),
        ("border", border.clone()),
        ("borderAccent", accent.clone()),
        ("borderMuted", blend(&bg, &fg, 0.15)),
        ("success", c2.clone()),
        ("error", c1.clone()),
        ("warning", c3.clone()),
        ("muted", muted.clone()),
        ("dim", dim.clone()),
        ("text", String::new()),
        ("thinkingText", muted.clone()),
        // Backgrounds & content
        ("selectedBg", blend(&bg, &accent, 0.15)),
        ("userMessageBg", message_bg.clone()),
        ("userMessageText", String::new()),
        ("customMessageBg", message_bg.clone()),
        ("customMessageText", String::new()),
        ("customMessageLabel", accent.clone()),
        ("toolPendingBg", blend(&bg, &fg, 0.04)),
        ("toolSuccessBg", blend(&bg, &c2, 0.12)),
        ("toolErrorBg", blend(&bg, &c1, 0.12)),
        ("toolTitle", accent.clone()),
        ("toolOutput", String::new()),
        // Markdown
        ("mdHeading", c5.clone()),
        ("mdLink", accent.clone()),
        ("mdLinkUrl", muted.clone()),
        ("mdCode", c6.clone()),
        ("mdCodeBlock", String::new()),
        ("mdCodeBlockBorder", border.clone()),
        ("mdQuote", muted.clone()),
        ("mdQuoteBorder", border.clone()),
        ("mdHr", border.clone()),
        ("mdListBullet", accent.clone()),
        // Tool diffs
        ("toolDiffAdded", c2.clone()),
        ("toolDiffRemoved", c1.clone()),
        ("toolDiffContext", muted.clone()),
        // Syntax
        ("syntaxComment", muted.clone()),
        ("syntaxKeyword", c5.clone()),
        ("syntaxFunction", accent.clone()),
        ("syntaxVariable", fg.clone()),
        ("syntaxString", c2.clone()),
        ("syntaxNumber", c3.clone()),
        ("syntaxType", c4.clone()),
        ("syntaxOperator", c6.clone()),
        ("syntaxPunctuation", muted.clone()),
        // Thinking level borders (subtle -> prominent)
        ("thinkingOff", dim.clone()),
        ("thinkingMinimal", muted.clone()),
        ("thinkingLow", c6.clone()),
        ("thinkingMedium", accent.clone()),
        ("thinkingHigh", c5.clone()),
        ("thinkingXhigh", c3.clone()),
        ("thinkingMax", c1.clone()),
        // Bash mode
        ("bashMode", c3.clone()),
    ];

    // Hand-rolled JSON: one small file isn't worth a serde_json dependency.
    let body = colors
        .iter()
        .map(|(k, v)| format!("    \"{}\": \"{}\"", k, v))
        .collect::<Vec<_>>()
        .join(",\n");

    let json = format!(
        "{{\n  \"$schema\": \"https://raw.githubusercontent.com/earendil-works/pi/main/packages/coding-agent/src/modes/interactive/theme/theme-schema.json\",\n  \"name\": \"muse\",\n  \"colors\": {{\n{}\n  }},\n  \"export\": {{\n    \"pageBg\": \"{}\",\n    \"cardBg\": \"{}\",\n    \"infoBg\": \"{}\"\n  }}\n}}\n",
        body,
        blend(&bg, &fg, 0.02),
        blend(&bg, &fg, 0.06),
        blend(&bg, &c3, 0.15),
    );

    // Canonical copy travels with the theme.
    let current_dir = get_current_link()?;
    fs::write(current_dir.join("pi.json"), &json)?;

    // Only install into pi's dir if pi is actually set up on this machine.
    if let Some(home) = dirs::home_dir() {
        let pi_agent = home.join(".pi/agent");
        if pi_agent.exists() {
            let pi_themes = pi_agent.join("themes");
            fs::create_dir_all(&pi_themes)?;
            fs::write(pi_themes.join("muse.json"), &json)?;

            match select_pi_theme(&pi_agent) {
                Ok(true) => println!("  Selected: pi theme \"muse\""),
                Ok(false) => {}
                Err(e) => eprintln!("  ⚠ could not select pi theme: {}", e),
            }
        }
    }

    Ok(())
}

/// Point pi's `settings.json` at the muse theme. Returns whether it changed.
///
/// The file holds unrelated user config (provider, model, thinking level), so
/// it is parsed and re-serialized rather than overwritten. If it exists but
/// can't be parsed we bail out instead of clobbering something we don't
/// understand.
fn select_pi_theme(pi_agent: &PathBuf) -> Result<bool> {
    let settings_path = pi_agent.join("settings.json");

    let mut settings: serde_json::Value = if settings_path.exists() {
        let contents = fs::read_to_string(&settings_path)?;
        if contents.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(&contents)
                .map_err(|e| anyhow!("{} is not valid JSON: {}", settings_path.display(), e))?
        }
    } else {
        serde_json::json!({})
    };

    let obj = settings
        .as_object_mut()
        .ok_or_else(|| anyhow!("{} is not a JSON object", settings_path.display()))?;

    if obj.get("theme").and_then(|v| v.as_str()) == Some("muse") {
        return Ok(false);
    }

    obj.insert("theme".to_string(), serde_json::json!("muse"));

    // Write via a temp file + rename so an interrupted run can't truncate the
    // user's settings.
    let mut body = serde_json::to_string_pretty(&settings)?;
    body.push('\n');

    let tmp = settings_path.with_extension("json.muse-tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, &settings_path)?;

    Ok(true)
}

/// OSC escape sequences that repaint a live terminal without a restart.
///   OSC 4;N  palette entry N   OSC 10/11/12  fg / bg / cursor
///   OSC 17/19  selection bg / fg
fn osc_payload(theme: &Theme) -> String {
    let bg = color_or(theme, "background", "#1e1e2e");
    let fg = color_or(theme, "foreground", "#cdd6f4");
    let cursor = color_or(theme, "cursor", &fg);
    let sel_bg = color_or(theme, "selection_background", &cursor);
    let sel_fg = color_or(theme, "selection_foreground", &bg);

    let mut seq = String::new();

    for i in 0..16 {
        let default_color = if i < 8 { "#45475a" } else { "#585b70" };
        let color = color_or(theme, &format!("color{}", i), default_color);
        seq.push_str(&format!("\x1b]4;{};{}\x07", i, color));
    }

    seq.push_str(&format!("\x1b]10;{}\x07", fg));
    seq.push_str(&format!("\x1b]11;{}\x07", bg));
    seq.push_str(&format!("\x1b]12;{}\x07", cursor));
    seq.push_str(&format!("\x1b]17;{}\x07", sel_bg));
    seq.push_str(&format!("\x1b]19;{}\x07", sel_fg));

    seq
}

/// Write an escape payload to a terminal device without ever blocking.
///
/// `O_NONBLOCK` keeps a full pty buffer from stalling us, `O_NOCTTY` stops the
/// device from becoming our controlling terminal, and the caller ignores
/// SIGTTOU so background writes can't suspend the process.
fn write_to_terminal(path: &PathBuf, payload: &str) -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;

    let Ok(mut file) = fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
    else {
        return false;
    };

    // Only speak to real terminals
    if unsafe { libc::isatty(file.as_raw_fd()) } != 1 {
        return false;
    }

    match file.write_all(payload.as_bytes()) {
        Ok(()) => {
            let _ = file.flush();
            true
        }
        Err(_) => false,
    }
}

/// Collect every pty device on the system (owned by others = open fails later).
fn terminal_devices() -> Vec<PathBuf> {
    let mut targets: Vec<PathBuf> = Vec::new();

    // Linux: /dev/pts/0, /dev/pts/1, ...
    if let Ok(entries) = fs::read_dir("/dev/pts") {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_numeric = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or(false);
            if is_numeric {
                targets.push(path);
            }
        }
    }

    // macOS: /dev/ttys000, /dev/ttys001, ...
    if let Ok(entries) = fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_pty = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| {
                    n.starts_with("ttys") && n.len() > 4 && n[4..].chars().all(|c| c.is_ascii_digit())
                })
                .unwrap_or(false);
            if is_pty {
                targets.push(path);
            }
        }
    }

    targets
}

/// Push colors into live terminals. Returns how many were repainted.
///
/// Writing to a pty slave sends data to the emulator on the master side, which
/// is how a running terminal picks up new colors without a restart. By default
/// only our own terminal is touched; `all` fans out to every pty we can open.
fn repaint_terminals(theme: &Theme, all: bool) -> usize {
    let payload = osc_payload(theme);

    // A background write to someone else's terminal can raise SIGTTOU, whose
    // default action would suspend us. Ignore it for the rest of the process.
    unsafe {
        libc::signal(libc::SIGTTOU, libc::SIG_IGN);
    }

    let targets = if all {
        terminal_devices()
    } else {
        vec![PathBuf::from("/dev/tty")]
    };

    targets
        .iter()
        .filter(|target| write_to_terminal(target, &payload))
        .count()
}

/// Every nvim RPC socket we can find.
///
/// nvim's default server address is `$XDG_RUNTIME_DIR/nvim.<pid>.<n>`; older
/// builds and `$XDG_RUNTIME_DIR`-less setups use `/tmp/nvim*/0`. Sockets of
/// exited instances can linger, but connecting to one fails immediately
/// (ECONNREFUSED), so stale entries cost microseconds rather than hanging.
fn nvim_sockets() -> Vec<PathBuf> {
    use std::os::unix::fs::FileTypeExt;

    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(rt) = std::env::var_os("XDG_RUNTIME_DIR") {
        dirs.push(PathBuf::from(rt));
    }

    let mut sockets = Vec::new();

    for dir in &dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            // Skip coc-nvim-*.log and friends; we want the RPC sockets only.
            if !name.starts_with("nvim.") {
                continue;
            }
            if entry
                .file_type()
                .map(|t| t.is_socket())
                .unwrap_or(false)
            {
                sockets.push(entry.path());
            }
        }
    }

    // Legacy layout: /tmp/nvimXXXX/0
    if let Ok(entries) = fs::read_dir("/tmp") {
        for entry in entries.flatten() {
            if !entry.file_name().to_string_lossy().starts_with("nvim") {
                continue;
            }
            let candidate = entry.path().join("0");
            if fs::metadata(&candidate)
                .map(|m| m.file_type().is_socket())
                .unwrap_or(false)
            {
                sockets.push(candidate);
            }
        }
    }

    sockets
}

/// Re-source the generated colorscheme in every running nvim. Returns how many
/// instances were restyled.
///
/// Setting highlights directly doesn't fire `ColorScheme`, so we raise it
/// explicitly for plugins that re-derive their colors from it (lualine's
/// `theme = "auto"`, among others).
fn reload_nvim() -> usize {
    let sockets = nvim_sockets();
    if sockets.is_empty() {
        return 0;
    }

    let Ok(current) = get_current_link() else {
        return 0;
    };
    let theme_file = current.join("nvim.lua");
    if !theme_file.exists() {
        return 0;
    }

    let expr = format!(
        "execute('luafile {}') . execute('doautocmd <nomodeline> ColorScheme muse')",
        theme_file.display()
    );

    let mut reloaded = 0;
    for socket in sockets {
        if remote_expr_with_timeout(&socket, &expr, std::time::Duration::from_secs(2)) {
            reloaded += 1;
        }
    }

    reloaded
}

/// Run `nvim --remote-expr` against one socket, giving up after `timeout`.
///
/// `--remote-expr` blocks until the server evaluates the expression, and an nvim
/// sitting in a prompt (or otherwise not reading input) never gets to it — which
/// hangs `muse apply` indefinitely. A theme reload is best-effort, so a stuck
/// instance gets skipped instead of stalling everything behind it.
fn remote_expr_with_timeout(socket: &PathBuf, expr: &str, timeout: std::time::Duration) -> bool {
    let Ok(mut child) = std::process::Command::new("nvim")
        .arg("--server")
        .arg(socket)
        .arg("--remote-expr")
        .arg(expr)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };

    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {}
            Err(_) => return false,
        }

        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }

        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

/// Reload ghostty if it's running. Uses D-Bus to trigger reload-config action.
/// Returns true if ghostty was reloaded, false if not running.
fn reload_ghostty() -> Result<bool> {
    // Check if gdbus is available
    if std::process::Command::new("gdbus")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_err()
    {
        return Ok(false);
    }

    // Try to invoke the reload-config action via D-Bus
    let output = std::process::Command::new("gdbus")
        .args(&[
            "call",
            "--session",
            "--dest", "com.mitchellh.ghostty",
            "--object-path", "/com/mitchellh/ghostty",
            "--method", "org.gtk.Actions.Activate",
            "reload-config",
            "[]",
            "{}",
        ])
        .output();

    match output {
        Ok(result) if result.status.success() => Ok(true),
        _ => Ok(false), // ghostty not running or D-Bus call failed
    }
}

/// Reload tmux if a server is running. No-op when tmux isn't available/running.
fn reload_tmux() -> Result<bool> {
    // Is tmux installed?
    if std::process::Command::new("tmux")
        .arg("-V")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_err()
    {
        return Ok(false);
    }

    // Is a server running? (`list-sessions` fails when no server)
    let running = std::process::Command::new("tmux")
        .arg("list-sessions")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if !running {
        return Ok(false);
    }

    let home = dirs::home_dir()
        .ok_or_else(|| anyhow!("Could not determine home directory"))?;
    let conf = home.join(".config/tmux/tmux.conf");

    let output = std::process::Command::new("tmux")
        .arg("source-file")
        .arg(&conf)
        .output()?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("tmux source-file failed: {}", err.trim()));
    }

    Ok(true)
}

fn cmd_apply(name: String, all_terminals: bool) -> Result<()> {
    ensure_dirs()?;
    init_default_themes()?;

    // Verify theme exists
    let theme = read_theme(&name)?;

    update_current_link(&name)?;

    // Generate configs
    regenerate_configs(&theme)?;

    println!("✓ Applied theme '{}'", name);
    println!("  Generated: ~/.config/muse/current/nvim.lua");
    println!("  Generated: ~/.config/muse/current/tmux.conf");
    println!("  Generated: ~/.config/muse/current/ghostty.conf");
    println!("  Generated: ~/.config/muse/current/daemon.toml");
    println!("  Generated: ~/.pi/agent/themes/muse.json");
    println!("  Generated: ~/.config/muse/current/wallpaper.png");

    reload_all(&theme, all_terminals);

    Ok(())
}

/// Write daemon config pointing to the active muse theme.
///
/// daemon already polls `~/.config/muse/current/colors.toml` directly, so this
/// config is mainly documentation. But it makes the daemon's theme source
/// explicit and consistent with the other app integrations.
fn generate_daemon_config(_theme: &Theme) -> Result<()> {
    if let Some(home) = dirs::home_dir() {
        let daemon_config_dir = home.join(".config/daemon");
        fs::create_dir_all(&daemon_config_dir)?;
        
        let config_path = daemon_config_dir.join("config.toml");
        let current_theme = get_current_theme().unwrap_or_else(|_| "(none)".to_string());
        
        let config = format!(
            "# Generated by muse\n\
             # daemon automatically syncs with the active muse theme\n\
             # Edit with: muse apply <theme> or muse edit\n\n\
             [theme]\n\
             # Current active theme\n\
             source = \"muse\"\n\
             name = \"{}\"\n\
             path = \"~/.config/muse/current/colors.toml\"\n",
            current_theme
        );
        
        fs::write(&config_path, config)?;
    }
    Ok(())
}

/// Wallpaper canvas, and how much of it the text may occupy.
const WALLPAPER_W: u32 = 2560;
const WALLPAPER_H: u32 = 1440;
const WALLPAPER_FILL: f32 = 0.88;

const DEFAULT_WALLPAPER_TEXT: &str = "WELCOME BACK SIR";

/// Monospace fonts that carry the block-drawing glyphs (U+2580..U+259F) ASCII
/// art is built from, best first.
///
/// A font missing them makes ImageMagick substitute per glyph, and the
/// substitute's advance width won't match, which shears every line sideways.
/// `Liberation-Mono` (the previous default) has no block glyphs at all.
const WALLPAPER_FONTS: &[&str] = &[
    "JetBrainsMono-NFM-Regular",
    "Adwaita-Mono",
    "Noto-Sans-Mono",
    "DejaVu-Sans-Mono",
    "Liberation-Mono",
];

fn wallpaper_text_path() -> Result<PathBuf> {
    Ok(get_muse_dir()?.join("wallpaper.txt"))
}

/// Seed `wallpaper.txt` so there's something to edit before the first apply.
fn ensure_wallpaper_text() -> Result<()> {
    let path = wallpaper_text_path()?;
    if !path.exists() {
        fs::write(&path, format!("{}\n", DEFAULT_WALLPAPER_TEXT))?;
    }
    Ok(())
}

/// macOS font file paths to try when `magick -list font` returns nothing.
/// ImageMagick accepts a file path for -font, so this bypasses the registry.
const MACOS_FONT_PATHS: &[&str] = &[
    "/Library/Fonts/JetBrainsMonoNFM-Regular.ttf",
    "/Library/Fonts/JetBrainsMono-Regular.ttf",
    "/System/Library/Fonts/Supplemental/AndaleMono.ttf",
    "/System/Library/Fonts/Menlo.ttc",
    "/System/Library/Fonts/Monaco.ttf",
    "/System/Library/Fonts/Courier New.ttf",
];

/// First candidate font ImageMagick actually knows about.
/// Falls back to probing macOS font file paths directly when the registry is empty.
fn pick_wallpaper_font() -> Result<String> {
    let out = std::process::Command::new("magick")
        .args(["-list", "font"])
        .output()?;

    let listing = String::from_utf8_lossy(&out.stdout);
    let known: Vec<&str> = listing
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Font: "))
        .map(str::trim)
        .collect();

    if let Some(font) = WALLPAPER_FONTS
        .iter()
        .find(|cand| known.contains(*cand))
        .map(|f| f.to_string())
    {
        return Ok(font);
    }

    // On macOS, `magick -list font` often returns nothing because ImageMagick
    // isn't wired up to the system font directories. Pass a file path instead.
    if let Some(path) = MACOS_FONT_PATHS.iter().find(|p| std::path::Path::new(p).exists()) {
        return Ok(path.to_string());
    }

    Err(anyhow!("no monospace font with block glyphs found for the wallpaper"))
}

/// Snap the art to a rigid character grid: returns the text and its column count.
///
/// Leading whitespace is load-bearing in ASCII art — it is what positions each
/// row — so lines must never be left-trimmed. (Trimming the whole blob is what
/// shifted the first row out of alignment with the rest.) Only blank lines above
/// and below the art are dropped, then every line is padded to the same width so
/// the label box is exactly the art's grid.
fn normalize_wallpaper_text(raw: &str) -> (String, usize) {
    let mut lines: Vec<String> = raw
        .replace('\t', "    ")
        .lines()
        .map(|l| l.trim_end().to_string())
        .collect();

    while lines.first().map(|l| l.is_empty()).unwrap_or(false) {
        lines.remove(0);
    }
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }

    let cols = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let padded: Vec<String> = lines
        .iter()
        .map(|l| format!("{}{}", l, " ".repeat(cols - l.chars().count())))
        .collect();

    (padded.join("\n"), cols)
}

/// Extra leading ImageMagick puts between lines, which shows up as dark seams
/// straight through stacked block glyphs. ~15% of the point size closes it.
fn wallpaper_interline_spacing(pointsize: u32) -> i32 {
    -((pointsize as f32 * 0.15).round() as i32)
}

/// Ask ImageMagick how big the rendered label would be, without writing a file.
fn measure_wallpaper_label(font: &str, pointsize: u32, text_file: &PathBuf) -> Result<(u32, u32)> {
    let out = std::process::Command::new("magick")
        .arg("-font")
        .arg(font)
        .arg("-pointsize")
        .arg(pointsize.to_string())
        .arg("+antialias")
        .arg("-interline-spacing")
        .arg(wallpaper_interline_spacing(pointsize).to_string())
        .arg(format!("label:@{}", text_file.display()))
        .arg("-format")
        .arg("%w %h")
        .arg("info:")
        .output()?;

    if !out.status.success() {
        return Err(anyhow!(
            "magick could not measure the wallpaper text: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let mut parts = raw.split_whitespace();
    let mut next = || -> Result<u32> {
        parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| anyhow!("unexpected magick geometry: {:?}", raw.trim()))
    };

    Ok((next()?, next()?))
}

/// Largest point size that fits the canvas, snapped so one character advance
/// lands on a whole pixel.
///
/// A fractional advance makes identical glyphs quantize differently along the
/// row, so a solid bar renders with uneven stroke widths and a wobbly grid.
fn fit_wallpaper_pointsize(font: &str, text_file: &PathBuf, cols: usize) -> Result<u32> {
    const REFERENCE: u32 = 12;
    const MAX: u32 = 120;
    const MIN: u32 = 8;

    let (ref_w, ref_h) = measure_wallpaper_label(font, REFERENCE, text_file)?;
    if ref_w == 0 || ref_h == 0 {
        return Ok(REFERENCE);
    }

    let scale = f32::min(
        WALLPAPER_W as f32 * WALLPAPER_FILL / ref_w as f32,
        WALLPAPER_H as f32 * WALLPAPER_FILL / ref_h as f32,
    );
    let ideal = ((REFERENCE as f32 * scale).round() as u32).clamp(MIN, MAX);

    if cols == 0 {
        return Ok(ideal);
    }

    // Give up a few pixels of size in exchange for a whole-pixel advance.
    for pointsize in (ideal.saturating_sub(6).max(MIN)..=ideal).rev() {
        let (w, _) = measure_wallpaper_label(font, pointsize, text_file)?;
        let advance = w as f32 / cols as f32;
        if (advance - advance.round()).abs() < 0.02 {
            return Ok(pointsize);
        }
    }

    Ok(ideal)
}

/// Render the text onto a themed canvas.
///
/// Two steps on purpose: the text becomes a transparent image first, then gets
/// composited dead-centre. Compositing a measured image is exact, whereas
/// centring text in one pass leans on font metrics (ascent/descent padding) and
/// drifts off-centre vertically.
fn render_wallpaper(
    font: &str,
    text_file: &PathBuf,
    cols: usize,
    bg: &str,
    fg: &str,
    out_path: &PathBuf,
) -> Result<()> {
    let pointsize = fit_wallpaper_pointsize(font, text_file, cols)?;
    let text_img = out_path.with_file_name(".muse-wallpaper-text.tmp.png");

    // +antialias: block glyphs must land on whole pixels or their edges blend
    // into the background and every cell shows a seam.
    let label = std::process::Command::new("magick")
        .arg("-background")
        .arg("transparent")
        .arg("-fill")
        .arg(fg)
        .arg("-font")
        .arg(font)
        .arg("-pointsize")
        .arg(pointsize.to_string())
        .arg("+antialias")
        .arg("-interline-spacing")
        .arg(wallpaper_interline_spacing(pointsize).to_string())
        .arg(format!("label:@{}", text_file.display()))
        .arg(&text_img)
        .output()?;

    if !label.status.success() {
        return Err(anyhow!(
            "magick could not render the wallpaper text: {}",
            String::from_utf8_lossy(&label.stderr).trim()
        ));
    }

    let composite = std::process::Command::new("magick")
        .arg("-size")
        .arg(format!("{}x{}", WALLPAPER_W, WALLPAPER_H))
        .arg(format!("xc:{}", bg))
        .arg(&text_img)
        .arg("-gravity")
        .arg("Center")
        .arg("-composite")
        .arg(out_path)
        .output()?;

    let _ = fs::remove_file(&text_img);

    if !composite.status.success() {
        return Err(anyhow!(
            "magick could not compose the wallpaper: {}",
            String::from_utf8_lossy(&composite.stderr).trim()
        ));
    }

    Ok(())
}

/// Generate the wallpaper: text from `~/.config/muse/wallpaper.txt`, colors from
/// the palette.
///
/// ASCII art is a character grid, so it is rendered with `label:` read from a
/// file rather than `-annotate`, which reflows the text and skews the grid.
fn generate_wallpaper(theme: &Theme) -> Result<()> {
    let current_dir = get_current_link()?;
    let wallpaper_path = current_dir.join("wallpaper.png");

    let bg = color_or(theme, "background", "#1e1e2e");
    let fg = color_or(theme, "foreground", "#cdd6f4");

    let config_text_path = wallpaper_text_path()?;
    let raw = if config_text_path.exists() {
        fs::read_to_string(&config_text_path)?
    } else {
        DEFAULT_WALLPAPER_TEXT.to_string()
    };

    let (text, cols) = normalize_wallpaper_text(&raw);
    if text.is_empty() {
        return Err(anyhow!("{} has no text to render", config_text_path.display()));
    }

    let font = pick_wallpaper_font()?;

    // Hand the art to ImageMagick via a file: as an argument, `%` and `@` get
    // reinterpreted as format escapes and the newlines/spacing are at the mercy
    // of argument handling.
    let text_file = current_dir.join(".muse-wallpaper-text.tmp");
    fs::write(&text_file, &text)?;

    let result = render_wallpaper(&font, &text_file, cols, &bg, &fg, &wallpaper_path);

    let _ = fs::remove_file(&text_file);
    result
}

/// Set wallpaper on Linux (Hyprland/Omarchy).
#[allow(dead_code)]
fn set_wallpaper_linux() -> Result<()> {
    if let Some(home) = dirs::home_dir() {
        let wallpaper_path = home.join(".config/muse/current/wallpaper.png");
        if !wallpaper_path.exists() {
            return Ok(()); // Wallpaper not generated yet
        }

        // Try omarchy's wallpaper command first (preferred on omarchy systems)
        let omarchy_result = std::process::Command::new("omarchy")
            .arg("theme")
            .arg("bg")
            .arg("set")
            .arg(&wallpaper_path)
            .output();

        if omarchy_result.is_ok() && omarchy_result.as_ref().unwrap().status.success() {
            return Ok(());
        }

        // Fallback 1: Try swaybg directly
        let swaybg_result = std::process::Command::new("pkill")
            .arg("-x")
            .arg("swaybg")
            .output();

        if swaybg_result.is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _ = std::process::Command::new("swaybg")
                .arg("-i")
                .arg(&wallpaper_path)
                .arg("-m")
                .arg("fill")
                .spawn();
            return Ok(());
        }

        // Fallback 2: Try swww
        let swww_result = std::process::Command::new("swww")
            .arg("img")
            .arg(&wallpaper_path)
            .output();

        if swww_result.is_ok() && swww_result.as_ref().unwrap().status.success() {
            return Ok(());
        }

        // Fallback 3: Try hyprpaper (for non-omarchy Hyprland setups)
        let _ = std::process::Command::new("hyprctl")
            .arg("hyprpaper")
            .arg("preload")
            .arg(&wallpaper_path)
            .output();
            
        let _ = std::process::Command::new("hyprctl")
            .arg("hyprpaper")
            .arg("wallpaper")
            .arg(format!(",{}", wallpaper_path.display()))
            .output();
    }
    Ok(())
}

/// Set wallpaper on macOS using osascript.
#[allow(dead_code)]
fn set_wallpaper_macos() -> Result<()> {
    if let Some(home) = dirs::home_dir() {
        let wallpaper_path = home.join(".config/muse/current/wallpaper.png");
        if !wallpaper_path.exists() {
            return Ok(()); // Wallpaper not generated yet
        }

        let script = format!(
            r#"tell application "Finder"
  set desktop picture to POSIX file "{}"
end tell"#,
            wallpaper_path.display()
        );

        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(&script)
            .output();
    }
    Ok(())
}

/// Detect current OS and set wallpaper accordingly.
fn set_wallpaper() -> Result<()> {
    #[cfg(target_os = "linux")]
    return set_wallpaper_linux();

    #[cfg(target_os = "macos")]
    return set_wallpaper_macos();

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    return Ok(()); // Unsupported OS, silently skip
}

/// Write every generated config for the current theme.
fn regenerate_configs(theme: &Theme) -> Result<()> {
    generate_nvim_config(theme)?;
    generate_tmux_config(theme)?;
    generate_ghostty_config(theme)?;
    generate_pi_config(theme)?;
    generate_daemon_config(theme)?;
    generate_wallpaper(theme)?;
    Ok(())
}

/// Push the theme into anything already running.
fn reload_all(theme: &Theme, all_terminals: bool) {
    let painted = repaint_terminals(theme, all_terminals);
    if painted > 0 {
        println!(
            "  Repainted: {} terminal{}",
            painted,
            if painted == 1 { "" } else { "s" }
        );
    }

    match reload_ghostty() {
        Ok(true) => println!("  Reloaded: ghostty"),
        Ok(false) => {}
        Err(e) => eprintln!("  ⚠ ghostty reload failed: {}", e),
    }

    match reload_tmux() {
        Ok(true) => println!("  Reloaded: tmux"),
        Ok(false) => {}
        Err(e) => eprintln!("  ⚠ tmux reload failed: {}", e),
    }

    let nvim_count = reload_nvim();
    if nvim_count > 0 {
        println!(
            "  Reloaded: {} nvim instance{}",
            nvim_count,
            if nvim_count == 1 { "" } else { "s" }
        );
    }

    match set_wallpaper() {
        Ok(()) => println!("  Updated: wallpaper"),
        Err(e) => eprintln!("  ⚠ wallpaper update failed: {}", e),
    }

    // daemon auto-polls every 2s, no explicit reload needed
    println!("  Updated: daemon config (picks up on next poll)");
}

/// Resolve an optional theme name to the current theme.
fn resolve_theme_name(name: Option<String>) -> Result<String> {
    match name {
        Some(n) => Ok(n),
        None => {
            let current = get_current_theme()?;
            if current == "(none)" {
                return Err(anyhow!(
                    "No theme is active. Run `muse apply <theme>` or pass --theme <name>."
                ));
            }
            Ok(current)
        }
    }
}

fn cmd_edit(theme_name: Option<String>, colors: Vec<String>, all_terminals: bool) -> Result<()> {
    ensure_dirs()?;
    init_default_themes()?;

    let name = resolve_theme_name(theme_name)?;
    let mut theme = read_theme(&name)?;
    let is_current = get_current_theme()? == name;

    let changed = if colors.is_empty() {
        interactive_edit(&mut theme, &name, is_current, all_terminals)?
    } else {
        let updates = parse_color_args(&colors)?;
        for (key, value) in &updates {
            let previous = theme.colors.get(key).cloned();
            theme.colors.insert(key.clone(), value.clone());
            match previous {
                Some(old) if &old == value => {}
                Some(old) => println!("{} {} {} → {} {}", swatch(&old), key, old, swatch(value), value),
                None => println!("{} {} (new) → {}", swatch(value), key, value),
            }
        }
        updates.len()
    };

    if changed == 0 {
        println!("No changes made.");
        return Ok(());
    }

    write_theme(&name, &theme)?;
    println!("✓ Saved {} change{} to '{}'", changed, if changed == 1 { "" } else { "s" }, name);

    if is_current {
        regenerate_configs(&theme)?;
        reload_all(&theme, all_terminals);
    } else {
        println!("  (not the active theme — run `muse apply {}` to use it)", name);
    }

    Ok(())
}

/// Walk the palette one color at a time, previewing each change live.
fn interactive_edit(
    theme: &mut Theme,
    name: &str,
    is_current: bool,
    all_terminals: bool,
) -> Result<usize> {
    println!("Editing '{}' — color by color", name);
    println!("  Enter a hex value (#rrggbb or #rgb) to change it");
    println!("  Press Enter to keep, 'q' to save and quit");
    if is_current {
        println!("  Changes preview live in your terminal");
    }
    println!();

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut changed = 0;

    for key in ordered_keys(theme) {
        let current = theme.colors.get(&key).cloned().unwrap_or_default();
        let shown = if current.is_empty() { "(unset)" } else { current.as_str() };

        loop {
            print!("  {} {:<22} {:<9} > ", swatch(&current), key, shown);
            io::stdout().flush()?;

            let Some(line) = lines.next() else {
                println!();
                return Ok(changed);
            };
            let input = line?.trim().to_string();

            if input.is_empty() {
                break;
            }
            if input.eq_ignore_ascii_case("q") {
                println!();
                return Ok(changed);
            }

            match normalize_hex(&input) {
                Ok(value) => {
                    if Some(&value) != theme.colors.get(&key) {
                        theme.colors.insert(key.clone(), value.clone());
                        changed += 1;

                        // Live preview so the next prompt is drawn in the new palette
                        if is_current {
                            repaint_terminals(theme, all_terminals);
                        }
                    }
                    break;
                }
                Err(e) => println!("    ✗ {}", e),
            }
        }
    }

    println!();
    Ok(changed)
}

fn cmd_get(theme_name: Option<String>, key: String) -> Result<()> {
    ensure_dirs()?;
    init_default_themes()?;

    let name = resolve_theme_name(theme_name)?;
    let theme = read_theme(&name)?;

    match theme.colors.get(&key) {
        Some(value) => {
            println!("{}", value);
            Ok(())
        }
        None => Err(anyhow!("Theme '{}' has no color '{}'", name, key)),
    }
}

fn cmd_copy(source: String, dest: String) -> Result<()> {
    ensure_dirs()?;
    init_default_themes()?;

    let theme = read_theme(&source)?;

    if get_themes_dir()?.join(&dest).exists() {
        return Err(anyhow!("Theme '{}' already exists", dest));
    }

    write_theme(&dest, &theme)?;

    println!("✓ Copied '{}' → '{}'", source, dest);
    println!("  Edit it with: muse edit --theme {}", dest);
    Ok(())
}

fn cmd_info(name: Option<String>) -> Result<()> {
    ensure_dirs()?;
    init_default_themes()?;

    let name = resolve_theme_name(name)?;
    let theme = read_theme(&name)?;

    println!("Theme: {}", name);
    println!();

    for key in ordered_keys(&theme) {
        match theme.colors.get(&key) {
            Some(value) => println!("  {} {:<22} {}", swatch(value), key, value),
            None => println!("  {:<4} {:<22} (unset)", "", key),
        }
    }

    println!();
    println!("Edit with: muse edit --theme {}", name);

    Ok(())
}

fn cmd_delete(name: String) -> Result<()> {
    ensure_dirs()?;

    let themes_dir = get_themes_dir()?;
    let theme_dir = themes_dir.join(&name);

    if !theme_dir.exists() {
        return Err(anyhow!("Theme '{}' not found", name));
    }

    let current = get_current_theme()?;
    if current == name {
        return Err(anyhow!(
            "Cannot delete the currently active theme '{}'. Apply a different theme first.",
            name
        ));
    }

    fs::remove_dir_all(&theme_dir)?;

    println!("✓ Deleted theme '{}'", name);
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    ensure_dirs()?;
    init_default_themes()?;

    match cli.command {
        Commands::New { name, colors } => cmd_new(name, colors)?,
        Commands::List => cmd_list()?,
        Commands::Current => cmd_current()?,
        Commands::Apply { name, all } => cmd_apply(name, all)?,
        Commands::Info { name } => cmd_info(name)?,
        Commands::Edit { theme, colors, all } => cmd_edit(theme, colors, all)?,
        Commands::Get { theme, key } => cmd_get(theme, key)?,
        Commands::Copy { source, dest } => cmd_copy(source, dest)?,
        Commands::Delete { name } => cmd_delete(name)?,
    }

    Ok(())
}
