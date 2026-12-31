# ADR 0010 — Remote machines: a headless core reached over SSH

Date: 2026-12-31. Status: accepted.

## Decision

- A server runs `antrod`, the same core built without the window (`--no-default-features
  --features server`), as a systemd user service that stays up with no client.
- A window connects by running `antrod bridge` through the user's own `ssh`, which joins the
  core's Unix socket to the connection. Antro opens no port, stores no key or password and
  leaves host checking to ssh. `BatchMode` is on: nothing can prompt.
- The window talks to one machine at a time; switching reloads it.
- Agents and their sign-ins live on the server. Antro copies no credentials there (ADR 0003).
- A remote core is never asked to retire for a newer window. Updating it is an explicit
  reinstall, which restarts the service.

## Consequences

A session waiting for approval waits until a window connects. Window and server are expected to
be of the same release; an older server answers "the core has no … call" to newer features.
Only x86_64 Linux servers are built for. Scheduled tasks, when added, belong in this service.
