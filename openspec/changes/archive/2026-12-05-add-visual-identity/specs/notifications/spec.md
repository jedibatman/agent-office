## ADDED Requirements

### Requirement: Helper Carries the App Icon
The notifier helper's build SHALL copy `macos/notifier/AppIcon.icns` into the bundle's `Contents/Resources/` before signing, and its `Info.plist` SHALL name it with `CFBundleIconFile`, so notifications and System Settings show the app icon.

#### Scenario: Bundle has the icon (`notifier_plist_names_app_icon_and_icns_exists`)
- **WHEN** the plist and the icon file in `macos/notifier/` are checked
- **THEN** the plist names `AppIcon` and `AppIcon.icns` is an `icns` file
