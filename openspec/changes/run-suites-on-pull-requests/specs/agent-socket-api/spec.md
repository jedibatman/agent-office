## MODIFIED Requirements

### Requirement: Same-User Peer Check
Every socket request SHALL come from a peer with the same user id as the service, or it SHALL get 401. A peer whose user id can't be read SHALL get 401 too, whatever token it carries.

#### Scenario: Different user (code-review check; no automated test)
- **WHEN** a process running as another user connects to the socket
- **THEN** the request gets 401

#### Scenario: Unreadable user (`unreadable_peer_is_refused`, `unconnected_peer_is_refused`)
- **WHEN** the system can't say which user is on the other end of a connection, and the request carries the current token
- **THEN** the request is refused
