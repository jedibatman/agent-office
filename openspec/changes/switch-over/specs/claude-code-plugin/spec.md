## REMOVED Requirements

### Requirement: Project-Scope Install During M3
**Reason**: M5 installs the plugin user-wide, as the owner decided on 12/3/2026 ("until M5").
**Migration**: uninstall the project-scope copy in the test folder, then follow "User-Scope Install".

## ADDED Requirements

### Requirement: User-Scope Install
From M5 the plugin SHALL be installed at user scope from the main checkout. The README SHALL give `claude plugin marketplace add <path to the main checkout> --scope user` and `claude plugin install agent-office@agent-office --scope user`, say to remove a project-scope copy first, and give the uninstall command for going back.

#### Scenario: README install steps (`readme_gives_user_scope_install`)
- **WHEN** a test reads `README.md`
- **THEN** it contains `claude plugin install agent-office@agent-office --scope user` and `claude plugin uninstall agent-office@agent-office --scope user`, and no longer says to install only at project scope
