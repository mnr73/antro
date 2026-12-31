# Sessions and chat

## Writing

Under the message box you choose the **model**, **effort** and **skills** for the session.
Changing model or effort applies from the next turn; the conversation is kept.

Drag a file from the file panel or your file manager into the box to add its path.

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
