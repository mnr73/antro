---
name: antro-server
description: Install, update, check or remove antrod, Antro's core for a Linux server, and find out why the desktop app cannot connect to it.
---

# Antro on a server

`antrod` keeps agents working on a server; the desktop app reaches it over the person's own SSH.
Linux x86_64, glibc 2.31 or newer. Docs: https://mnr73.github.io/antro/server/

Ask before installing, updating or removing anything on a server.

## Install and update

On the server, as a normal user:

```sh
curl -fsSL https://mnr73.github.io/antro/install.sh | sh -s -- --server
```

Updating is the same command. It restarts the service, which **stops agents working there**.
Keep the server and the desktop app on the same release.

The person signs in to the agents there themselves (`claude auth login`,
`opencode auth login`). Never copy credentials to a server.

In the app: **Machines**, then add `user@host`, an ssh alias or `ssh://user@host:port`.

## When it does not connect

1. `ssh -o BatchMode=yes <destination> true` must work: nothing can prompt for a password.
2. `ssh <destination> '~/.local/bin/antrod version'` must print a version.
3. `ssh <destination> 'systemctl --user status antrod; journalctl --user -u antrod -n 50'`
4. "the core has no ... call": the server is older than the app; update it.
5. Agents die on logout: `sudo loginctl enable-linger <user>`.

## Remove

```sh
systemctl --user disable --now antrod
rm ~/.local/bin/antrod ~/.config/systemd/user/antrod.service
```

Data stays in `~/.local/share/antrod`.
