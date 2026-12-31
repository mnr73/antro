# Skills for AI agents

Antro ships two skills, so an agent can work with Antro itself:

| Skill | What it can do |
| --- | --- |
| `antro-settings` | change the sounds, theme and text size, or the built-in sounds in the source |
| `antro-server` | install, update and troubleshoot [a server](/server/) |

## Use them

In **Settings → Skills** press **Add them**. Then pick the skill under **Skills** at the top right of a session and ask,
for example: *"make the finished sound softer"*.

The app writes them to `~/.config/tech.mnr.antro/skills/`. The source is in
[`skills/`](https://github.com/mnr73/antro/tree/main/skills), for agents used outside Antro.

The skills reach appearance and sounds only. Projects, accounts, approval modes and permissions
stay in your hands, and the agent's own permission prompts apply to every file it writes.
