// A click on one of the app's notifications (D11), in the running menu or a
// freshly launched app: a page notification opens its page, an update
// notice (it has no `page` entry) opens the menu.

/// What a click asks for.
public enum ClickRoute: Equatable, Sendable {
    /// Run `agent-office open -- <page-id>`.
    case openPage(String)
    /// Open the status menu.
    case showMenu
    /// Do nothing: a dismiss, or a page entry that isn't a page id.
    case nothing
}

public enum ClickRouter {
    /// The route for a notification response: `isDefaultAction` is whether
    /// it was the click on the notification itself
    /// (`UNNotificationDefaultActionIdentifier`), and `userInfo` the
    /// notification's.
    public static func route(isDefaultAction: Bool, userInfo: [AnyHashable: Any]) -> ClickRoute {
        guard isDefaultAction else { return .nothing }
        guard let entry = userInfo["page"] else { return .showMenu }
        guard let page = entry as? String, isPageId(page) else { return .nothing }
        return .openPage(page)
    }
}
