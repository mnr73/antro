#!/bin/sh
# Installs or updates antrod on a server reached with your own ssh configuration.
#   scripts/server/install.sh user@host
# Updating restarts the service, which stops agents that are working there.
set -eu
dest=${1:?usage: install.sh user@host}
dir=$(cd "$(dirname "$0")" && pwd)

arch=$(ssh -- "$dest" uname -m)
[ "$arch" = x86_64 ] || { echo "only x86_64 servers are supported so far, not $arch" >&2; exit 1; }
binary=$("$dir/build.sh")

ssh -- "$dest" 'mkdir -p "$HOME/.local/bin" "$HOME/.config/systemd/user"'
scp -q "$binary" "$dest:.local/bin/antrod.new"
ssh -- "$dest" 'chmod 755 "$HOME/.local/bin/antrod.new" && mv "$HOME/.local/bin/antrod.new" "$HOME/.local/bin/antrod"'
scp -q "$dir/antrod.service" "$dest:.config/systemd/user/antrod.service"

if ssh -- "$dest" 'systemctl --user daemon-reload' 2>/dev/null; then
    ssh -- "$dest" 'systemctl --user enable -q antrod && systemctl --user restart antrod'
    # Without lingering the service stops when you log out. This asks for your sudo password.
    ssh -t -- "$dest" 'loginctl show-user "$USER" -p Linger | grep -q yes || sudo loginctl enable-linger "$USER"'
else
    echo "No systemd user session: antrod starts on the first connection and is not kept across reboots."
fi

ssh -- "$dest" '"$HOME/.local/bin/antrod" version'
echo "Now add $dest under Machines in Antro. Sign in to each agent on the server, for example: claude auth login"
