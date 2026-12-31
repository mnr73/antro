---
name: antro-settings
description: Change how the Antro desktop app looks and sounds (theme, text size, muting, the sounds for finished / approval / question / error), or change the sounds it ships with.
---

# Antro settings

Antro reads these files. Everything is under `~/.config/tech.mnr.antro/`
(`$XDG_CONFIG_HOME/tech.mnr.antro/` if that variable is set).

## Sounds

A file in `sounds/` replaces a built-in sound:

| File name | Plays when |
| --- | --- |
| `done` | an agent finished its turn |
| `approval` | an agent needs permission |
| `question` | a turn ended with a question |
| `error` | something failed |

Name it `sounds/<name>.wav` (or `.mp3`, `.ogg`, `.flac`, `.m4a`), under 5 MB, one file per name:
remove the other extensions of that name. Delete the file to get the built-in sound back. It is
read each time it plays; no restart is needed. Settings > Sounds has a Test button.

To use a file the person gave you, copy it there under the right name. To make a new one, this
writes a short chime with only the Python standard library (change the notes, in Hz):

```python
import math, pathlib, struct, wave

def chime(name, notes, step=0.14, volume=0.3, rate=44100):
    folder = pathlib.Path.home() / ".config/tech.mnr.antro/sounds"
    folder.mkdir(parents=True, exist_ok=True)
    frames = bytearray()
    for note in notes:
        for i in range(int(rate * step)):
            t = i / rate
            fade = min(1, t / 0.005) * math.exp(-t * 18)
            frames += struct.pack("<h", int(32767 * volume * fade * math.sin(2 * math.pi * note * t)))
    with wave.open(str(folder / f"{name}.wav"), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes(bytes(frames))

chime("done", [523, 659, 784])
```

## Appearance and muting

`preferences.json`, applied when the Antro window next gets the focus:

```json
{ "theme": "system", "scale": 110, "chatSize": 14, "sounds": true }
```

- `theme`: `dark`, `light` or `system`
- `scale` (percent): 90, 100, 110, 125, 140 or 150
- `chatSize` (pixels): 13, 14, 15, 16 or 18
- `sounds`: `false` mutes

Edit the existing file and keep it valid JSON; other values are ignored.

## The sounds Antro ships with

To change the built-in ones for everybody, in a checkout of Antro's source, edit the note lists
in `SOUNDS` in `src/lib/sounds.ts` (frequencies in Hz), then run `pnpm test && pnpm build`.

## Do not

- Do not edit `antro.db` or talk to `core.sock` to change settings. Projects, sessions,
  accounts, approval modes and permissions are for the person to change in the app.
