# Spec Delta: Page Store

## ADDED Requirements

### Requirement: The Unattended Request Belongs to One Version
Every publish SHALL set the page's unattended-requested version to the new version when the publish carries the request, and clear it otherwise, for new and existing pages alike. The page view SHALL report `unattended_requested: true` only while that version is the current one, and SHALL no longer carry `confirmed_version`.

#### Scenario: Request then none (`unattended_request_is_cleared_by_plain_republish`)
- **WHEN** a page is published at version 1 with the request and again at version 2 without it
- **THEN** its unattended-requested version is empty and the view reads `unattended_requested: false`

#### Scenario: Take-over without the request (`takeover_without_request_clears_it`)
- **WHEN** session B takes over a requested page by publishing without the request
- **THEN** the page reads `unattended_requested: false`

### Requirement: Publish Keeps a Hook-Recorded Folder
A publish SHALL update its session's `folder` and `config_dir` only while the session has never reported a hook; once a hook has reported, only hooks SHALL change them.

#### Scenario: Publish from a subfolder (`publish_does_not_move_hook_recorded_folder`)
- **WHEN** a session's hook recorded folder `/p` and it then publishes from `/p/sub`
- **THEN** its folder is still `/p`

#### Scenario: Publish-only session (`publish_sets_folder_before_any_hook`)
- **WHEN** a session that never sent a hook publishes from `/q` and then from `/q/sub`
- **THEN** its folder is `/q/sub`
