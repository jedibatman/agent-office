## ADDED Requirements

### Requirement: Update Notifications
In `notify` mode the service SHALL post one notification per newly available version. In `auto` mode it SHALL post one after an automatic install succeeds, and one when a version fails its preflight. Clicking any of them SHALL open Settings at Updates.

#### Scenario: Once per version (`update_notification_once_per_version`)
- **WHEN** two checks in a row find the same available version in `notify` mode
- **THEN** one notification is posted

#### Scenario: After automatic install (`auto_install_notifies_after_restart`)
- **WHEN** an automatic install restarts the service on the new version
- **THEN** one "Agent Office updated" notification names the version
