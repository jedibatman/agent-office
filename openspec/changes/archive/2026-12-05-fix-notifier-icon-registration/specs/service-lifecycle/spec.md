## ADDED Requirements

### Requirement: Notifier Registered With LaunchServices
`service install` SHALL ask LaunchServices to register `<home>/AgentOfficeNotifier.app` again each time it places a new copy, so notifications use the helper's current icon; a failed registration SHALL be one warning, and install SHALL go on. `service uninstall` SHALL ask LaunchServices to forget the helper before removing it, ignoring errors. Both SHALL go through the installer's fakeable system-call trait, with arguments passed directly, never through a shell.

#### Scenario: Registered after the copy (`install_registers_the_new_notifier_with_launchservices`)
- **WHEN** install's file step runs with a notifier bundle beside the binary
- **THEN** it asks to register `<home>/AgentOfficeNotifier.app` after the new copy is in place, before the service is bootstrapped

#### Scenario: Registration fails (`install_warns_and_goes_on_when_registration_fails`)
- **WHEN** the registration call fails
- **THEN** install warns once, keeps the new helper and bootstraps the service

#### Scenario: No helper, no registration (`install_without_a_notifier_registers_nothing`)
- **WHEN** install runs with no notifier bundle beside the binary
- **THEN** it asks to register nothing

#### Scenario: Forgotten on uninstall (`uninstall_unregisters_the_notifier_before_removing_it`)
- **WHEN** uninstall's file step runs against test targets holding the notifier bundle
- **THEN** it asks to unregister the bundle before removing it
