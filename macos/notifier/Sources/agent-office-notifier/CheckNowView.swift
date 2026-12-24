// Check Now, the one menu item Agent Office draws itself
// (keep-menu-open-on-check D1): choosing a standard item closes the menu,
// and an item with a view of its own can do its work and leave it open.
// It has to pass for a standard item, so everything here copies one: the
// look (`DESIGN.md`, Menu Bar), the keyboard, and what accessibility sees.

import AppKit

/// The item. Accessibility sees it alone, as it sees a standard item: its
/// title and badge, whether it is enabled, and a press (D8). The view and
/// all in it stay out of the accessibility tree.
final class CheckNowItem: NSMenuItem {
    let row: CheckNowView
    private let choose: () -> Void
    private var badgeText: String?

    @MainActor
    init(title: String, badges: [String], choose: @escaping () -> Void) {
        row = CheckNowView(title: title, badges: badges)
        self.choose = choose
        super.init(title: title, action: #selector(chosen), keyEquivalent: "")
        target = self
        view = row
        row.onChoose = { [weak self] in self?.chosen() }
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("not from a nib") }

    /// The badge beside the title, whether it can be chosen, and whether the
    /// menu has a column for check marks, which moves every title along.
    @MainActor
    func update(badge: String?, enabled: Bool, hasStateColumn: Bool) {
        badgeText = badge
        isEnabled = enabled
        row.update(badge: badge, enabled: enabled, hasStateColumn: hasStateColumn)
    }

    @objc private func chosen() {
        if isEnabled { choose() }
    }

    override func accessibilityTitle() -> String? {
        [title, badgeText].compactMap { $0 }.joined(separator: ", ")
    }

    override func isAccessibilityEnabled() -> Bool { isEnabled }

    override func accessibilityPerformPress() -> Bool {
        guard isEnabled else { return false }
        choose()
        return true
    }

    /// A standard item answers this as it does a press.
    override func accessibilityPerformPick() -> Bool { accessibilityPerformPress() }
}

/// How the running macOS lays out a menu row (D9). The height and the check
/// mark column are measured from standard menus that are never shown; the
/// rest was read off macOS 27.
@MainActor
private enum RowMetrics {
    static let height = size(rows: 2).height - size(rows: 1).height
    static let stateColumn = size(rows: 1, checked: true).width - size(rows: 1).width
    static let titleInset: CGFloat = 16
    static let badgeInset: CGFloat = 16
    static let badgePadding: CGFloat = 8
    static let badgeHeight: CGFloat = 16
    static let gap: CGFloat = 20
    static let highlightInset: CGFloat = 5
    static var highlightRadius: CGFloat {
        if #available(macOS 26, *) { return 8 }
        return 4
    }

    private static func size(rows: Int, checked: Bool = false) -> NSSize {
        let menu = NSMenu()
        for _ in 0..<rows {
            let item = NSMenuItem(title: "Check Now", action: nil, keyEquivalent: "")
            item.state = checked ? .on : .off
            menu.addItem(item)
        }
        return menu.size
    }
}

/// The row: title, badge and highlight.
final class CheckNowView: NSView {
    var onChoose: () -> Void = {}
    private var badge: String?

    private let titleLabel: NSTextField
    private let badgeLabel = NSTextField(labelWithString: "")
    private let pill = NSView()
    private let highlight = NSVisualEffectView()
    private var enabled = true
    private var hasStateColumn = false
    /// The menu has this item highlighted.
    private var highlighted = false
    /// A click just chose it: AppKit drops the highlight then, though the
    /// pointer hasn't moved, so the row keeps it until the pointer leaves.
    private var held = false
    private var isLit: Bool { enabled && (highlighted || held) }

    /// `badges` are the ones to leave room for, so the menu keeps its width.
    init(title: String, badges: [String]) {
        titleLabel = NSTextField(labelWithString: title)
        super.init(frame: .zero)
        titleLabel.font = .menuFont(ofSize: 0)
        badgeLabel.font = .systemFont(ofSize: NSFont.labelFontSize, weight: .medium)

        highlight.material = .selection
        highlight.state = .active
        highlight.isEmphasized = true
        highlight.wantsLayer = true
        highlight.layer?.cornerRadius = RowMetrics.highlightRadius
        highlight.layer?.cornerCurve = .continuous
        pill.wantsLayer = true
        pill.layer?.cornerRadius = RowMetrics.badgeHeight / 2
        for view in [highlight, pill, titleLabel, badgeLabel] {
            addSubview(view)
            view.setAccessibilityElement(false)
            (view as? NSControl)?.cell?.setAccessibilityElement(false)
        }
        setAccessibilityElement(false)

        let widest = badges.map { badge in
            badgeLabel.stringValue = badge
            return badgeLabel.fittingSize.width
        }.max() ?? 0
        badgeLabel.stringValue = ""
        let width = RowMetrics.titleInset + RowMetrics.stateColumn + titleLabel.fittingSize.width + RowMetrics.gap
            + widest + 2 * RowMetrics.badgePadding + RowMetrics.badgeInset
        // The width now is the least; the menu stretches the row to its own.
        setFrameSize(NSSize(width: ceil(width), height: RowMetrics.height))
        autoresizingMask = .width
        paint()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a nib") }

    func update(badge: String?, enabled: Bool, hasStateColumn: Bool) {
        self.badge = badge
        self.enabled = enabled
        self.hasStateColumn = hasStateColumn
        if !enabled { held = false }
        badgeLabel.stringValue = badge ?? ""
        needsLayout = true
        paint()
    }

    /// The menu highlighted this item, another one (`other`), or none.
    func menuHighlighted(_ this: Bool, other: Bool) {
        highlighted = this
        if this || other { held = false }
        paint()
    }

    func menuClosed() {
        highlighted = false
        held = false
        paint()
    }

    /// Taken out of the menu (the service stopped): nothing is highlighted
    /// when it comes back.
    override func viewWillMove(toWindow newWindow: NSWindow?) {
        super.viewWillMove(toWindow: newWindow)
        if newWindow == nil { menuClosed() }
    }

    // MARK: - Drawing

    override func layout() {
        super.layout()
        highlight.frame = bounds.insetBy(dx: RowMetrics.highlightInset, dy: 0)
        let title = titleLabel.fittingSize
        let x = RowMetrics.titleInset + (hasStateColumn ? RowMetrics.stateColumn : 0)
        // A label draws its text 2 points in from its frame.
        titleLabel.frame = NSRect(x: x - 2, y: (bounds.height - title.height) / 2, width: title.width, height: title.height)
        let size = badgeLabel.fittingSize
        let width = size.width - 4 + 2 * RowMetrics.badgePadding
        pill.frame = NSRect(
            x: bounds.width - RowMetrics.badgeInset - width, y: (bounds.height - RowMetrics.badgeHeight) / 2,
            width: width, height: RowMetrics.badgeHeight)
        badgeLabel.frame = NSRect(
            x: pill.frame.minX + RowMetrics.badgePadding - 2, y: (bounds.height - size.height) / 2,
            width: size.width, height: size.height)
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        paint()
    }

    private func paint() {
        let lit = isLit
        highlight.isHidden = !lit
        pill.isHidden = lit || badge == nil
        let text: NSColor = lit ? .selectedMenuItemTextColor : enabled ? .labelColor : .disabledControlTextColor
        titleLabel.textColor = text
        // macOS doesn't grey a badge with its item.
        badgeLabel.textColor = lit ? text : .labelColor
        effectiveAppearance.performAsCurrentDrawingAppearance {
            pill.layer?.backgroundColor = NSColor.labelColor.withAlphaComponent(0.11).cgColor
        }
        // The keyboard comes here only while the row is lit. Taking it always
        // would open the menu with Check Now already picked (D7).
        guard let window else { return }
        if lit, window.firstResponder !== self {
            window.makeFirstResponder(self)
        } else if !lit, window.firstResponder === self {
            window.makeFirstResponder(nil)
        }
    }

    // MARK: - Choosing

    override var acceptsFirstResponder: Bool { isLit }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(
            rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self))
    }

    override func mouseExited(with event: NSEvent) {
        held = false
        paint()
    }

    override func mouseUp(with event: NSEvent) {
        guard enabled, bounds.contains(convert(event.locationInWindow, from: nil)) else { return }
        held = true
        paint()
        onChoose()
    }

    /// Return, Enter and Space choose it, as they do a standard item.
    override func keyDown(with event: NSEvent) {
        if enabled, [36, 76, 49].contains(event.keyCode) {
            onChoose()
        } else {
            super.keyDown(with: event)
        }
    }
}
