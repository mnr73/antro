# Running it on a server

The server runs `antrod`, Antro's core without a window. Agents keep working there after you
disconnect. Your desktop app connects to it over your own SSH.

## Requirements

Linux on x86_64 with glibc 2.31 or newer (Ubuntu 22.04+, Debian 11+), an SSH login with a key,
and the agent CLIs.

## 1. Install on the server

```sh
curl -fsSL https://mnr73.github.io/antro/install.sh | sh -s -- --server
```

This puts `antrod` in `~/.local/bin`, starts it as a systemd user service and enables lingering,
so it survives logout and reboot (this step may ask for `sudo`). Use a normal user, not root.

## 2. Sign in to the agents there

```sh
claude auth login
opencode auth login
```

Antro copies no credentials to the server.

## 3. Connect

In the desktop app open **Machines** and add the destination: `user@host`, an alias from
`~/.ssh/config`, or `ssh://user@host:port`. Nothing can prompt for a password, so
`ssh user@host true` must work on its own first.

Antro opens no port on the server; it runs `antrod bridge` over SSH.

## Update

Run the install command on the server again. It restarts the service, which **stops agents that
are working there**. Keep the desktop app and the server on the same release.

## Check and remove

```sh
systemctl --user status antrod
journalctl --user -u antrod

systemctl --user disable --now antrod
rm ~/.local/bin/antrod ~/.config/systemd/user/antrod.service
```

Data is in `~/.local/share/antrod`.
