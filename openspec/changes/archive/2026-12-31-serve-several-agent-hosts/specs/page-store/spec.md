## ADDED Requirements

### Requirement: A Publish Names Its Host
A publish SHALL carry the publishing session's host beside its folder and records folder, and SHALL store all three under the same rule: only while the session has never sent a lifecycle signal (see `session-tracking`, Sessions Record Their Host).

#### Scenario: Folder and host move together (`publish_sets_host_with_the_folder`)
- **WHEN** a session that never sent a signal publishes from `/q` under `host-a` and then from `/r` under `host-b`
- **THEN** its folder is `/r` and its host `host-b`; after a signal from `host-a` in `/p`, a third publish from `/r` under `host-b` changes neither
