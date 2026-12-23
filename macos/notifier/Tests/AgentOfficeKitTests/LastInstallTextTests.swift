// The Last Install line (status-menu, "Updates Section Status"), in the
// words of add-self-update D6's wording table, its lead-in in Title Case
// (keep-menu-open-on-check D3).
@testable import AgentOfficeKit
import Foundation
import XCTest

final class LastInstallTextTests: XCTestCase {
    let now = Date(timeIntervalSince1970: 1_800_000_000)

    func install(_ outcome: String, to: String? = "0.2.0", ago: TimeInterval = 300) -> LastInstall {
        LastInstall(from: "0.1.0", to: to, outcome: outcome, ms: Int64((now.timeIntervalSince1970 - ago) * 1000))
    }

    func text(_ outcome: String, to: String? = "0.2.0") -> String? {
        LastInstallText(install(outcome, to: to), running: "0.1.0", now: now).second
    }

    func testLastInstallTextMatchesWordingTable() {
        // None yet.
        let none = LastInstallText(nil, running: "0.1.0", now: now)
        XCTAssertEqual(none.first, "Last Install: None Yet")
        XCTAssertNil(none.second)
        XCTAssertEqual(none.text, "Last Install: None Yet")

        // The heading names when.
        let done = LastInstallText(install("installed", ago: 300), running: "0.2.0", now: now)
        XCTAssertEqual(done.first, "Last Install, 5m Ago:")
        XCTAssertEqual(done.text, "Last Install, 5m Ago: Updated from 0.1.0 to 0.2.0.")
        XCTAssertEqual(LastInstallText(install("installed", ago: 3 * 86_400), running: "0.2.0", now: now).first, "Last Install, 3d Ago:")
        XCTAssertEqual(LastInstallText(install("installed", ago: 20), running: "0.2.0", now: now).first, "Last Install, Just Now:")

        // Every row of the table.
        XCTAssertEqual(text("installed"), "Updated from 0.1.0 to 0.2.0.")
        XCTAssertEqual(text("not_applied"), "Restarted, but 0.2.0 didn't take over. Still on 0.1.0.")
        XCTAssertEqual(text("swap_failed"), "Couldn't put 0.2.0 in place. Still on 0.1.0. Try installing again.")
        for code in ["fetch_failed", "download_failed"] {
            XCTAssertEqual(text(code), "Couldn't download 0.2.0. Try again later.")
        }
        let why = [
            "checksum_mismatch": "the download didn't match its checksum",
            "bad_archive": "the archive held unexpected files",
            "signature_mismatch": "its code signature didn't match",
            "wrong_version": "it reported a different version",
            "bad_signature": "the update list's signature didn't check out",
        ]
        for (code, reason) in why {
            XCTAssertEqual(
                text(code),
                "0.2.0 failed its download checks (\(reason)). Not installed. It will be tried again after the next check."
            )
        }
        XCTAssertEqual(
            text("preflight_failed"),
            "0.2.0 couldn't open a copy of your database. Not installed, and it won't be tried automatically again. To try anyway, run agent-office update --to 0.2.0."
        )
        XCTAssertEqual(text("run_open"), "0.2.0 wasn't installed because an unattended run started. Try again when it ends.")
        XCTAssertEqual(text("cancelled"), "Install of 0.2.0 stopped (cancelled).")
        XCTAssertEqual(text("something_new"), "Install of 0.2.0 stopped (something_new).")

        // `{version}` is the running version, which may differ from `from`.
        XCTAssertEqual(
            LastInstallText(install("not_applied"), running: "0.1.5", now: now).second,
            "Restarted, but 0.2.0 didn't take over. Still on 0.1.5."
        )

        // A null `to` reads "the update", capitalised to start a sentence.
        XCTAssertEqual(text("installed", to: nil), "Updated from 0.1.0 to the update.")
        XCTAssertEqual(text("download_failed", to: nil), "Couldn't download the update. Try again later.")
        XCTAssertEqual(text("not_applied", to: nil), "Restarted, but the update didn't take over. Still on 0.1.0.")
        XCTAssertEqual(
            text("bad_archive", to: nil),
            "The update failed its download checks (the archive held unexpected files). Not installed. It will be tried again after the next check."
        )
        XCTAssertEqual(text("run_open", to: nil), "The update wasn't installed because an unattended run started. Try again when it ends.")
        XCTAssertEqual(text("cancelled", to: nil), "Install of the update stopped (cancelled).")
        XCTAssertTrue(text("preflight_failed", to: nil)!.hasPrefix("The update couldn't open a copy of your database."))

        // Versions are one plain line.
        let odd = LastInstall(from: "0.1.0\n", to: "0.2.0\u{202E}\tx", outcome: "installed", ms: 0)
        XCTAssertEqual(LastInstallText.outcome(odd, running: "0.1\u{0007}.0"), "Updated from 0.1.0 to 0.2.0 x.")
        XCTAssertEqual(
            LastInstallText.outcome(LastInstall(from: "a", to: "b", outcome: "not_applied", ms: 0), running: "0.1\u{0007}.0"),
            "Restarted, but b didn't take over. Still on 0.1.0."
        )

        // A code that isn't code-shaped isn't echoed.
        XCTAssertEqual(text("Free text\nhere"), "Install of 0.2.0 stopped (unknown).")
    }
}
