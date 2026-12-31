# Sessions and chat

## Writing

Under the message box you choose the **model** and **effort**; **Skills** at the top right opens a panel that picks the skills, and can send your skill
folders with the next message.
Changing model or effort applies from the next turn; the conversation is kept.

Drag a file from the file panel or your file manager into the box to add its path.

## While the agent works

- **Queue** (`Enter`): the message is sent when the turn ends. Until then you can edit or remove
  it. It waits even if you close the window. If the turn is stopped or fails, it is sent after
  your next one.
- **Tell now** (`Ctrl`+`Enter`, Claude Code only): the agent gets it after the tool it is
  running, without stopping.

The approval mode can be changed at any time. A request already on screen still needs your
answer. Model and effort apply from your next message.

## Approvals

When the agent needs permission, a card shows the request and what it would do.

| Mode | What happens |
| --- | --- |
| Ask first | every request the agent raises is shown to you (default) |
| Auto edits | the agent's own `acceptEdits` mode |
| Auto | the agent's own `auto` mode |
| Approve all | Antro answers "allow once" to each request, and logs it |

The agent's deny rules apply in every mode. Every decision is listed under
**Settings → Permissions**. With no window open, the agent waits.

## Closing the window

Agents keep working. The background core exits after ten minutes with no window and nothing
running. **Settings → General** can stop it at once.

## Navigating

The map at the right edge of the chat shows your messages; click one to jump there. Double-click
a title to rename a session.
