// Editing an open menu in place (keep-menu-open-on-check D7): which items
// go and which come in, by `MenuEntry.id`, so the ones that stay keep their
// item, their highlight and an open submenu.

/// One step from the old menu to the new.
public enum MenuEdit: Equatable, Sendable {
    /// Remove the item at this index.
    case remove(at: Int)
    /// Insert the new menu's entry with this index, at this index.
    case insert(at: Int)
}

/// Turns the ids `old` into `new`, applied in order: removals first, the
/// highest index first; then insertions, the lowest first. As few as can
/// be, so an id whose order against every other shared id is unchanged is
/// never touched.
public func menuEdits(from old: [String], to new: [String]) -> [MenuEdit] {
    new.difference(from: old).map { change in
        switch change {
        case .remove(let offset, _, _): return .remove(at: offset)
        case .insert(let offset, _, _): return .insert(at: offset)
        }
    }
}
