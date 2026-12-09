## REMOVED Requirements

### Requirement: User-Scope Install
**Reason**: Its install steps moved from the README to `docs/operations.md` (restructure-docs D1, D11), and the main-checkout marketplace is no longer an install path.
**Migration**: See "User-Scope Install From the Plugin Folder"; its test is `operations_gives_user_scope_install`.

## ADDED Requirements

### Requirement: User-Scope Install From the Plugin Folder
The plugin SHALL be installed at user scope from `<home>/claude-plugin`, the folder `service install` writes; a marketplace still registered on a checkout is moved there once. `docs/operations.md` SHALL say to remove a project-scope copy first, give the user-scope marketplace and install commands, and give the refresh commands (a marketplace update, then a plugin update).

#### Scenario: Operations install steps (`operations_gives_user_scope_install`)
- **WHEN** a test reads `docs/operations.md`
- **THEN** it contains `claude plugin uninstall agent-office@agent-office --scope project`, `claude plugin marketplace add`, `claude plugin install agent-office@agent-office --scope user`, `claude plugin marketplace update agent-office` and `claude plugin update agent-office@agent-office --scope user`, and doesn't contain `claude plugin install agent-office@agent-office --scope project`
