#!/bin/bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

INSTALL_DIR="${1:-$HOME/.local/bin}"
SHARE_DIR="$HOME/.local/share/muse"

echo "Building muse..."
cargo build --release

mkdir -p "$INSTALL_DIR"
mkdir -p "$SHARE_DIR/themes"

# Replace via a temp file + rename: overwriting a binary that is currently
# executing fails with ETXTBSY ("Text file busy"), but swapping in a new inode
# always works and leaves running processes on the old one.
cp target/release/muse "$INSTALL_DIR/.muse.new"
chmod +x "$INSTALL_DIR/.muse.new"
mv -f "$INSTALL_DIR/.muse.new" "$INSTALL_DIR/muse"

# Install bundled theme files
if [ -d "themes" ]; then
    cp themes/*.toml "$SHARE_DIR/themes/"
    echo "✓ Installed bundled themes to $SHARE_DIR/themes/"
fi

echo "✓ Installed muse to $INSTALL_DIR/muse"
echo "  Theme configs: ~/.config/muse/themes/"
echo "  Bundled themes: $SHARE_DIR/themes/"
echo ""
echo "Try it out:"
echo "  muse list"
echo "  muse apply catppuccin-latte"
echo ""
echo "Add your own themes by creating .toml files in $SHARE_DIR/themes/"
echo ""
echo "If $INSTALL_DIR is not in PATH, add:"
echo "  export PATH=\"$INSTALL_DIR:\$PATH\""
