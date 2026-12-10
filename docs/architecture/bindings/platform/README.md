# Platform

The Platform is the operating system and packaging that the Office Service runs on (see [Roles](../../concepts.md#roles)), and this component contract lists what any platform must provide for Agent Office to run there.

## What It Must Provide

- **Supervisor.** A way to start the Office Service when the owner logs in, start it again after any exit (no more often than every few seconds), stop it on request, and give it its environment and a place for its log. Answers can wait for hours, so the service must be there when they arrive.
- **Private Home.** A folder per owner that only the owner can read, a way to make every file the service creates owner-only, and a rename that replaces a file in one step. The store, the Agent Channel secret and the service's details live there, and a reader must never see half a file.
- **Agent Channel.** A local channel that only processes on the same machine can reach, that can be made owner-only, and that tells the service which user is on the other end from the connection itself. This is the first of the two checks on every Agent Channel request ([Rules That Hold Everywhere](../../concepts.md#rules-that-hold-everywhere)). If the channel is named by a path, the path's length limit must fit the home.
- **Owner Channel.** A local-only HTTP listener that the owner's browser can reach and other machines can't, on an address and port the service can choose and record. The Owner UI runs in the browser, and the browser guards are described in [security](../../security.md).
- **Single-Instance Lock.** A lock the service holds for its whole life, which is let go when the process dies for any reason, and which another process can test without waiting. It keeps one writer per home, and it tells a status check that the service is alive even when the service is too slow to answer.
- **Owner Notification.** A way to show the owner a notice when a page starts waiting, which opens that page when clicked. The service works without it: only the notice is lost.
- **Consent Prompt.** A prompt drawn outside the browser, which a web page can't draw or click, that only the person at the machine can answer. It must take its text as data, never as script, and must report a clear yes; anything else, a timeout included, counts as no. It is the first key of a reopen ([Rules That Hold Everywhere](../../concepts.md#rules-that-hold-everywhere)).
- **Browser Opener.** A way to open an address in the owner's default browser without putting the address in a process's arguments or in any log. The address carries the pairing code.
- **Process Control.** A way to start a child process in its own process group, give it arguments one by one with no shell between, end the whole group (a polite stop first, then a forced one after a grace period), and tell whether a process id is alive and when it started. The Reopen Policy must be able to end a run on Stop, at its time cap and at shutdown, and the **Liveness Check** of the agent host needs to spot a process id that now belongs to another process.
- **Release Packaging.** A way to build, sign and pack the binary and its helpers so the platform runs them without warnings, and so each release can be checked against the owner's own signing identity before it is published. Releases are installed from a download, not built on the machine.
- **Install Layout.** Where the installed binary lives (inside the home, put in place in one step so a running binary is never overwritten), a link to it on the program search path, and where logs go. The Agent and the host integration run the Agent Client by name, so it must be on the search path they see.

## Bindings

- [Today's platform](macos.md): how it meets each capability above, where in the code, and how clean the boundary is.

A new platform gets its own page in this folder, with one row per capability.
