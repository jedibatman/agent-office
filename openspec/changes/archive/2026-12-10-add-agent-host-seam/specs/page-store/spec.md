## MODIFIED Requirements

### Requirement: Session Ids and Folders
A session id SHALL be 1 to 128 characters of `[A-Za-z0-9_-]`, not starting with `-`; publish, claim and the held count SHALL refuse any other with `InvalidData{path:"session"}`. The rule keeps an id safe as a single program argument and as a file name. A publish SHALL carry an absolute `folder` and `records_dir` (where the agent host keeps its records of the session), or be refused with `InvalidData{path}` naming the field.

#### Scenario: Bad session id (`rejects_bad_session_id`)
- **WHEN** an agent publishes with a session id that is empty, longer than 128 characters, starts with `-`, or holds anything but `A-Z`, `a-z`, `0-9`, `_` and `-`
- **THEN** the publish is refused with `InvalidData{path:"session"}` and nothing is written; ids such as `session-a` and UUIDs are accepted

#### Scenario: Relative folder (`rejects_relative_or_empty_folder`)
- **WHEN** an agent publishes with a relative or empty `folder` or `records_dir`
- **THEN** the publish is refused with `InvalidData{path:"folder"}` or `InvalidData{path:"records_dir"}` and nothing is written

### Requirement: Publish Keeps a Hook-Recorded Folder
A publish SHALL update its session's `folder` and `records_dir` only while the session has never sent a lifecycle signal; once a signal has reported, only signals SHALL change them.

#### Scenario: Publish from a subfolder (`publish_does_not_move_hook_recorded_folder`)
- **WHEN** a session's signal recorded folder `/p` and it then publishes from `/p/sub`
- **THEN** its folder is still `/p`

#### Scenario: Publish-only session (`publish_sets_folder_before_any_hook`)
- **WHEN** a session that never sent a signal publishes from `/q` and then from `/q/sub`
- **THEN** its folder is `/q/sub`
