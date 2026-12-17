## ADDED Requirements

### Requirement: A Native Client Pairs in One Process
A native client of the Owner Channel, such as the status menu, SHALL get its pairing code over the agent socket and redeem it with `POST /api/pair` in the same process, with the code held only in memory between the two calls. The code and the session token SHALL never be put in a process's arguments, a URL, any output, a log, a file or the Keychain. The client SHALL meet the Host, Origin and header checks as a browser does, sending the cookie in its own `Cookie` header.

#### Scenario: Code and token stay in memory (`testPairingKeepsCodeAndTokenInMemory`)
- **WHEN** the menu's client pairs against a test socket server and a stubbed `/api/pair` in a temp home
- **THEN** the code appears only in the `/api/pair` request body, no file in the temp home changed but the server's own, and nothing the client logged holds the code or the token
