# Install and update

## Requirements

- Linux on x86_64. Ubuntu 22.04+ and Debian 12+ get a `.deb`; other distributions an AppImage.
- At least one agent CLI, installed and signed in:
  [Claude Code](https://code.claude.com/docs) 2.1.358 or newer,
  [OpenCode](https://opencode.ai) 2.7.0 or newer, or
  [Codex](https://developers.openai.com/codex) 0.180.0 or newer.

## Install

```sh
curl -fsSL https://mnr73.github.io/antro/install.sh | sh
```

The script downloads the latest release, checks it against the release's SHA-256 checksums and
installs it. A `.deb` asks for your `sudo` password.

| Option (after `sh -s --`) | Effect |
| --- | --- |
| `--appimage` | AppImage in `~/.local/bin`, no root needed |
| `--version vX.Y.Z` | that release instead of the latest |
| `--server` | the [server core](/server/) instead of the app |

You can also download a package from the
[releases page](https://github.com/mnr73/antro/releases).

## Update

Antro looks for a new release when it starts and marks the Settings icon. Open
**Settings → General** and press **Update and restart**. A `.deb` asks for your password. Every
update is signed, and one with a wrong signature is refused.

Running the install command again does the same.

Agents that are working during an update keep going; the background core is replaced once they
are idle.

## Windows and macOS

On Windows, install inside WSL2 (not tested yet). There is no macOS build yet.

## Uninstall

```sh
sudo apt remove antro          # .deb
rm ~/.local/bin/antro ~/.local/share/applications/antro.desktop   # AppImage
```

Your projects and history stay in `~/.local/share/tech.mnr.antro`; delete that folder to remove
them too.
