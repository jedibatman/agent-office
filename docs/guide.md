# Agent Office Guide

Coding agents publish pages; you answer them in your browser; the answers go back to the session that asked. Run a release's `service install` once, register the plugin once in Claude Code, Codex or both, then `agent-office open` to pair your browser. Pages wait for you in Waiting on You, the menu bar shows how many wait, notifications tell you when one starts waiting, and with Unattended Reopen turned on, a closed session can pick up your answers without you watching. The service checks for new releases and tells you, and `agent-office update` installs them. Installing, upgrading and fixing problems are in [operations.md](operations.md).

## Getting Started

Install the service from a release with its `service install`, which puts `agent-office` on your `PATH`, installs the notifier, writes the plugins, and starts the service ([operations.md](operations.md#install-from-a-release) has the steps and what install does). Register the plugin once in each app you use ([Claude Code](operations.md#install-the-claude-code-plugin), [Codex](operations.md#install-the-codex-plugins)); until then its hooks and skill don't run there. Then open the browser UI:

```sh
agent-office open
```

`agent-office open` opens the page list in your default browser and pairs that browser with the service, which the first use needs. Pass a page id to open that page instead. A paired browser stays paired for 30 days after its last use. If a browser shows Not Paired, run `agent-office open` again.

## The Menu Bar

Agent Office sits in the menu bar as a desk lamp. While pages wait on you, their count shows beside it ("99+" above 99); the lamp greys out while the service isn't running. Click it for the menu, which follows macOS's own light or dark look:

- **Header.** The version and the service's state: Running; Running · Reconnecting… (the menu lost its live link but the service still runs, so the rest keeps what it last showed); Restarting… while an update install restarts the service; Starting…; or Not Running, when the menu holds only Start Service and Quit Agent Office.
- **Waiting on You.** The five most recently changed of the pages waiting on you, each with how long ago it changed. Choose one to open it in your browser. Open Waiting on You… and Open All Pages… open those views.
- **Updates.** Check Now, with when it last checked. Clicking it leaves the menu open: it reads Checking…, and the line under it shows the result. That line reads Up To Date, says what is installing or why the check failed, or becomes Install and the version when there is an update; choose it to install. If an install can't start, or a check fails while an update is known, a second line says why. Then how the last install went, and the Updates (Off, Notify, Install Automatically) and Channel (Stable, Prerelease) submenus, with the current choice checked. While an install runs, Check Now and both submenus are greyed.
- **Keep Questions on Pages.** Checked while it's on ([Keep Questions on Pages](#keep-questions-on-pages)).
- **Unattended Reopen.** Checked while it's on ([Unattended Reopen](#unattended-reopen)).
- **Quit Agent Office** (⌘Q).

**Turning things on asks on your Mac.** Choosing Install Automatically, or turning Unattended Reopen on, shows the same macOS dialog as the command line. The item reads "Confirm on Your Mac…" until you answer, and only the dialog's Turn On switches it on. Turning either off asks nothing. Keep Questions on Pages switches at once either way, since it gives an agent no new power.

**Quit stops Agent Office.** Quit Agent Office asks first, then stops the service along with the menu: agents can't publish pages or get your answers until you open Agent Office again. Open it from Spotlight, Finder or the Dock to start both; `agent-office service start` in a terminal, and the next login, do the same. Opening Agent Office while it runs opens the menu. If the service stops some other way while the menu still runs, choose Start Service.

**Two login items.** System Settings › General › Login Items & Extensions lists Agent Office twice under Allow in the Background: one entry starts the service, the other the menu. Leave both on; switching one off stops that part from starting. Merging them into one entry seems to need an app signed with an Apple Developer ID, which Agent Office isn't.

**Notification clicks.** With the menu running, clicking a "Waiting on you" notification opens its page, and clicking an update notification opens the menu. With the menu not running, the click starts Agent Office first, then does the same.

## The Page List and Page Controls

The list has two layouts, List and Cards. The Layout switch at the end of the toolbar, in the page list and in Waiting on You, flips between them, and the browser remembers the choice (List until you pick).

In List, the list is a table with column headings and one line per page; in a window under 48 rem (768 pixels at the usual text size) the headings go and each page takes a few lines, with every field kept. Its columns: the page type as an icon, the title, the repo of the session that made it, its state (a Waiting, Closed or Rewriting pill, or nothing while it's open), the agent as a dot (working, running unattended or idle) or an unplugged icon (not listening; the words are in its tooltip and its name), how long ago the page last changed, Open in Claude (empty when there is no session to open), a Pin toggle (pressed while pinned) and Delete. Icons show their name in a tooltip when you rest on them or tab to them. Waiting rows have a bar in the waiting colour on their left edge, and every second row is striped.

Waiting on You sits above All Pages. Search matches every word you type against a page's title, id and session name; the filter shows All, Waiting, Open or Closed pages; the sort is Recently Changed, Newest, Oldest or A to Z. All three live in the address, so Back undoes them.

In Cards, each page is a card in a grid, as many across as fit: a small live drawing of the page, its title, how many answers haven't been delivered yet, the repo and age, then the type, state, agent, Open in Claude (where there is a session to open), Pin and Delete, each in the same place on every card. A click on the drawing or the title opens the page; hovering or focusing a card doesn't open a page card (the pop-up described below). Only cards near the screen draw their page.

The table holds still while the pointer or keyboard focus is on it, and the grid while keyboard focus is in it or its delete confirm step is open: changes are counted on the line above instead of moving anything, and apply when you leave or press Show Now. A page deleted meanwhile is greyed in place. Otherwise the grid's cards slide to their new places (they jump when the system asks for reduced motion), and a click on a card that just moved does nothing.

- **Page cards.** Rest the pointer on a row for half a second, or keep keyboard focus on its title as long, and a card beside or below the row shows the page's type, title, state, owner, what its agent is doing, when it changed, answers not yet delivered, whether it's pinned, and a small live drawing of the page. It closes when the pointer or focus leaves, on Escape, on a click elsewhere or when the list scrolls. A click on the type, state or agent cell opens it at once and keeps it open until you close it. Only you open a card: a row that moves under a still pointer opens nothing.
- **Top bar.** It stays at the top of the window as you scroll, on every screen. Comment cards and previews pass behind it; only a dialog covers it.
- **Finder.** Command-K (or Control-K) opens it from any screen. Type to narrow, Up and Down to move, Enter to open, Escape to close; focus goes back where it was. On a wide enough window a Preview pane beside the results shows the highlighted page's card.
- **Pins.** A pinned page stays at the top of All Pages and Waiting on You until you press its Pin toggle again, in every open tab.
- **Delete from a row.** Opens the same confirm step as the page's own Delete, as a dialog over the list, naming the page.
- **Clear Closed Pages.** Lists the closed, unpinned pages it will delete, and apart from them the ones it keeps because an answer hasn't reached their session yet. The lists don't change while it's open. Confirming deletes only the pages listed; one an agent reopened, republished or you pinned since is kept, and one that gained an answer since is refused; both are named, and nothing is retried.
- **Toasts.** When a page starts waiting on you, a short note shows at the bottom right for 10 seconds, with Open and Dismiss. It never takes focus or changes the page you're on; the pointer or focus on it keeps it showing. Pages already waiting when the tab loads, and the page you're looking at, get none.
- **Agent indicator.** Working while the session's turn is going, Running Unattended while an unattended run is open, else Idle (a turn with no hook for 30 minutes reads Idle), or not listening. It shows as a mark in rows and cards, and as a mark and words in each page's made-by line, which also names the session and when the page last changed.
- **Unplugged icon: "Idle, not listening".** The session is idle and nothing would tell it about an answer from you. Your answers are kept, but they wait until the session next runs. To get it listening again, send that session any message (for Codex, see [Codex Sessions](#codex-sessions)). For several Claude Code sessions at once, tell any session in the Claude desktop app to reconnect your sessions ([Reconnecting Your Sessions](#reconnecting-your-sessions)); that skips a session with nothing left to hear about, such as one whose only open page is the Work Status board. The icon appears after 10 seconds, because a session stops listening for a moment whenever it picks up an answer or Agent Office restarts. It goes as soon as the session listens or works again. A session busy with a single step for over 30 minutes can show it too; it gets your answer when that step ends.
- **Yellow warning: "Not listening, answer not delivered".** A small triangle on the unplugged icon means this page holds an answer, message or comment of yours that the session hasn't received. Do the same as for the icon alone; the triangle goes once the session has your answer, or sooner if it starts listening or working again.
- **Closed pages.** In rows and cards, a closed page keeps the plain idle dot unless an answer is stuck on it, so old pages don't hide the ones that need you. To check one, point at its title in List, open it, or look at it in the finder's preview: those always say when the session isn't listening.
- **Pages being rewritten.** An agent marks a page Rewriting when the page isn't good to answer as it stands: your feedback sent it back to the drawing board, or it is making the next version or having it reviewed. The page leaves Waiting on You, and its old version stays in view, greyed, under a banner with the agent's reason. You can't submit it, but you can still comment or send a message, and picks and edits you haven't sent are kept for the new version (if that is another type of page, only [what you typed](#answering-a-page) is). When it comes, the page waits on you again. If the agent stopped partway, send a message or, if it isn't listening, reconnect its session; you can always delete the page. A report can be marked too.
- **Closed sessions.** The icon can't tell a session you closed from an open one that stopped listening. With [Unattended Reopen](#unattended-reopen) on, a closed Claude Code session may still be reopened to take your answer, even though its pages say it isn't listening. The yellow warning can show there too until the run starts, which can take up to 5 minutes after the session's last one. If you closed the session, the page says Unattended reopen requested, and the setting was on when you answered, you needn't do anything. The exception is a plain comment, or a reply in its thread, on a page still in Waiting on You: it waits, warning and all, until you submit the page or send an Ask ([Unattended Reopen](#unattended-reopen)). If the session is still open, send it a message.
- **Open in Claude.** Brings up the session that owns the page in the Claude desktop app. It ends the made-by line on a page, and is an icon before Pin in rows and cards. Sessions run in a terminal don't have it, and a desktop session from before this feature gets it the next time it runs. A desktop session you later resume in a terminal keeps it, and it opens the session in the app. After you clear a session, its older pages still open that same desktop session, which now shows the new conversation. A page published by a `claude -p` run inside a desktop session opens that session. If you've deleted the session, the app shows an empty pane. If opening fails, "Not opened" and a code show beside the control or in the row or card; press again to retry.
- **Message.** The button in a page's header brings the message box into view and puts focus in it. In the box, Enter sends, and Shift, Cmd, Ctrl or Option with Enter starts a new line; a hint beside the counter says so.
- **Try Again.** If a page can't be read, its error line has Try Again, which reads it again.

## Page Types

Agents publish eight types of page: options (pick per question), decisions (a yes or no, or a choice, per change), plan (approve a plan with choices inside it), draft (approve text before it is posted), checks (steps filling in as they run), work (the shared Work Status board), report (a write-up) and blocks. You can comment on all of them, though on the Work Status board only on its summary ([Reports and Charts](#reports-and-charts)). A page can become another type at the same address, such as options that lead to a plan ([Answering a Page](#answering-a-page)); checks and work pages never do.

A draft opens as text, just as it would be posted, so you can read it and comment on its words. Edit Text opens it in a text box to change, and Show Text (Show Rendered for a Markdown draft) goes back, keeping what you typed. An edit you haven't sent opens in its box when you come back to the page. While a draft shows your edit, its words take no comments, since they are yours, but the draft as a whole still does. Reset to Agent Text drops the edit. An Edited tag at the top of the card says the text is yours rather than the agent's.

If the agent rewrites a draft you had edited, the draft shows the agent's new text and your edit moves to an Earlier Edits tab on that draft, with a count. The tab lists each edit by the version it was last on, newest first; open one to read it. Restore puts it back in the draft and keeps what you had typed there in its place, so you can switch back. Earlier edits stay, reloads included, until you submit the page with them listed, or it is closed or deleted. If the page becomes another type, they move to What You Had Typed ([Answering a Page](#answering-a-page)). They are kept in this browser only.

A block page mixes text, callouts, tables, code, diffs, images and folded groups with typed inputs: one or several picks, text fields, numbers (a box or a slider), dates, yes or no switches, and a pick per table row. A field can show only when an earlier answer calls for it; hidden fields are never sent. Inputs with a default start at it, and Submit names the first input that still needs an answer. The plugin's skill gives agents the block catalogue. An image spans the column with its caption under it, and a button per frame, such as Before and After, switches what it shows; click the image to see it full size.

When an agent recommends an option, its card says why under "Why I Recommend This": agent-office refuses a page that recommends one without a reason. It checks that there is a reason, not that it is a good one, so comment on a thin one to get more. Pages published before that rule may have none.

On a decisions page, each card is a yes or no, or a choice:

- **A yes or no** is for a change the agent recommends, so Approve carries the Recommended mark. The card says why, and "If You Reject" says what happens then.
- **A choice** is for everything else, such as two ways to do something, or something the agent advises against. Each button is named after what it does and says what happens, and the mark is on the agent's pick.

On a page of drafts, the mark is on Approve or Skip, and the heading over the reason names the same button; a page with a single draft may have no mark. Apart from that, agent-office refuses a page that leaves these out. It can't tell whether the agent chose the right kind of card, or whether what it says is true, so comment when a card doesn't add up. A page that only asks you to confirm facts has plain buttons, and pages published before this rule keep Approve, Reject and Defer.

An option can show a mock-up, on options pages, in plan and draft questions, and in a block page's picks; so can each change on a decisions page. It sits small under the name, and "3 frames" in its corner means it has more to show, such as Before and After. "After, 2 of 2" there means the agent chose which picture the card shows, and names it. Click it, or press Enter on it, to see it full size; that never picks the option or decides the change, and it works on a closed page too. The full-size view starts at the first picture, whichever one the card shows, so you see Before and then After. In it:

- **Left and Right** (or Previous and Next) go through the options, or the changes, that have mock-ups. An image on a block page stands alone.
- **1 to 4** (or the named buttons) switch frames.
- **Pick This** picks the option you are looking at, and the view stays open so you can keep comparing. It isn't there on a page you can't answer, nor for a change or an image.
- **Escape**, Close or a click outside the view closes it.

If the agent publishes a new version while you look, the view stays where it is and shows the new picture, or says the mock-up was removed. "Mock-up didn't load" comes with Try Again; "Mock-up no longer kept" means its image has been deleted. The page list and the finder show an icon in a mock-up's place.

Code in any of a page's Markdown, such as a fence in a summary, a plan step or a reply, is coloured by its language, the first word after the opening backticks, in GitHub's light or dark colours to match your mode. Code in a language it doesn't know, or very long code, stays plain. Every piece of code has Copy, and code longer than 20 lines shows its first 20 with Show All; find in page still finds the folded lines and opens them.

A `diff` or `patch` fence holding patch text, as `git diff` or `diff -u` prints it, draws as a diff: file by file, each with its path, its added and removed counts, Copy for that file's part of the patch, and Split, which shows old and new side by side. Each line keeps its `+` or `-`, and its code is coloured by the file's extension. A marker such as "18 unchanged lines" stands where hunks skip lines: those lines aren't in the patch, so they can't be shown. Long files fold after 20 lines of code like other code, and in a diff of more than five files the sixth onward start collapsed. Text that doesn't parse as a patch shows as plain code coloured as a diff.

A Markdown file in a diff also has Rendered, beside Split. It draws the file's lines as a formatted document with the changes marked: removed words struck through, added words underlined, and a whole new or removed block with a coloured edge and a `+` or `−`. With Split it shows the old document beside the new one. A new or deleted file is drawn clean, under a note that says which it is. Only the lines in the patch can be drawn, so a table or list that the patch cuts off can look odd. You can comment in Rendered as in the diff, and a comment made in one shows in the other. A comment on something Rendered doesn't draw, such as a table's `|---|` line, has no highlight there; opening it from the Comments index shows the diff again.

## Reports and Charts

A report page shows an agent's write-up, in Markdown or HTML, and you can comment on any passage. You can comment the same way on what an agent wrote on any other page: a summary, an option's name, reason, pros and cons, a proposed change, a plan section, a draft, a step's detail, a table's cells. It works on a page you have answered and on a closed one too. Labels, buttons and your own words take no comments, and a selection that runs over several texts is cut to the first. Select the text, and once you let go of the mouse (or the key, if you selected from the keyboard), a Comment icon appears just after the end of the selection. Press it and a small box opens in its place, under the selection, showing what you quoted: write your text and press Enter to send it, or Shift with Enter for a new line. Cancel or Escape closes the box without sending, and your selection and the icon come back. A click elsewhere closes the box too while it is empty; once you have written something it stays. A selection over 500 characters shows "Comments can quote at most 500 characters." instead. The box keeps your text and its place if the agent publishes a new version while you write, and the comment is sent on the version you selected. Select again and press the icon to change what you quote: the box moves to the new selection and keeps what you wrote. Your comments stay highlighted on the text. Rest the pointer on a highlight, or Tab to its marker, and its thread shows in a card beside it: what you quoted, your comment, and the agent's replies. Click the highlight (in an option this never picks it), press the card's pin, or press Enter on the marker to keep the card open at the right edge of the page; it stays until you close it, click anywhere outside it, or press Escape, and nothing the agent does moves or closes it. In a long thread the quote and the close button stay at the top as you scroll, and on a large window the card is wider. As soon as your comment is saved, the card offers Reply, which opens a box in the card and adds to that thread (a half-written reply waits for you if the card closes); until the agent has replied, the card also shows whether it has taken your comment. Answers and Messages starts with a Comments index listing every comment on the page, older versions' included: what you quoted, your comment, and where it stands (Not Delivered, Taken, Replied, Set Aside, or Not Sent with Dismiss if it was refused; "Reply Not Sent …, waiting for the agent" means only your later reply was refused, and the agent still has the comment), with a dot when the agent has replied and you haven't read it yet. Show on a row scrolls to the highlight, sideways too in a wide table or a long line of code, and opens its card.

To comment on a whole item rather than on some words, point at it: an option, a question, a change, a section, a step, a block or the summary shows the same icon in its top right corner. Pressing it never picks the option; clicking anywhere else on its card still does. On a touch screen the icon is always there. The item then has a small marker beside its icon, with a number when it holds more than one comment. Press it to open the first, and use Previous and Next in the card for the others.

There is one button for a question and for feedback, and the agent tells which from your words. It answers a question in the thread and changes nothing because of it; it acts on feedback, within the page's own work, and says in the thread what it did. If your words could mean either, it answers and asks before changing anything.

The page once had a second button, Ask. Comments made with it keep their Ask tag in the card and in the Comments index, and their pill. While one is unanswered, a pill at the bottom of the page says "Waiting for the agent's answer" (or how many answers), and changes to "The agent answered" when it comes. Show takes you to the answer; opening its card yourself does too, once the answer is where you can see it. Hide puts the pill away until you reply in that thread or a reply comes, though reloading the page brings it back. It waits the same whether the agent has your question yet or not: the question's row in the Comments index says which. An answer you haven't read is still marked if you leave the page and come back in the same tab. If the question is set aside or can't be sent, the pill goes and that row says why. An Ask never sends a toast or a macOS notification.

Send closes the box and opens the comment's thread in its place, where the agent's reply shows. It stays beside your text, and in view, when the agent changes the page around it. A click elsewhere on the page closes it. A reply counts as read once you could see it: in its open thread, or by the comment's row in the Comments index.

Comments carry on to a new version. One whose words are still there stays highlighted, and its row and card say "Made on version N". One whose words changed, or moved to where the page can't tell which of several copies you meant, says "Outdated" and has no highlight: the item it was on carries it on its marker, which is dashed when everything there is Outdated. If the item itself is gone, the comment is only in the Comments index, and its card opens beside the row. A comment on something the page doesn't show just now says "Not shown now". If that is because its group is folded, Show opens the group and goes to it. Show also opens code, or a file in a diff, that you had closed over the comment's words.

On a narrow window (under 56 rem, about 900 pixels at the usual text size) a thread you open shows in a sheet at the bottom of the window instead of beside the text, and the reply pill and notifications move up above it; Close, Escape or a tap on the page above it puts it away. Resizing or zooming the window keeps whatever you were writing. On a phone-width window (under 40 rem) no card shows on hover: tap a highlight to open its thread at the bottom, and after you select text the icon sits below the selection, clear of the system's own selection menu, which the page leaves alone; it opens the box in the sheet too.

From the keyboard, Tab to a highlight's marker (after the page's own links and controls) to read its thread in a card, and press Enter to keep it open with focus inside; Escape closes it and puts you back on the marker. The marker's name says the comment's state, and "new reply" when the agent has replied and you haven't read it. The Comments index lists every thread too, with Show on each row. To start a comment, Tab to an item's icon and press Enter. A question and its options are one Tab stop: Up and Down move between the question and its options, and Home and End go to the ends. When the box closes you are back on the icon, even if the agent has moved the item meanwhile. To quote some words instead, select them with the browser's caret browsing (F7 in Chrome and Edge), then press Tab to reach Comment.

A Markdown report can hold line, bar and scatter charts, which agents write as `chart` code blocks (the plugin's skill gives the format). An agent can keep a chart current during a run by patching its points into the page's live state: the chart redraws in place without a new version, and without moving your scroll, focus, selection or comment highlights. Each chart has a legend when it has two or more series, a hover read-out and Show Table, which lists every point. HTML reports don't draw charts.

Code and diffs in a Markdown report are drawn the same way, and you can comment on them as on any other text: a comment on folded lines or a collapsed diff file opens them, and comments made before code was coloured still land on the same text. A comment on a diff's header lines (`diff --git`, `index`, `---`, `+++`) is kept but not highlighted, since the view shows those lines only as the file's path, and listed in the Comments index as Outdated. Code in HTML reports stays plain.

## Answering a Page

- **After Submit.** Your picks, Other text, notes and draft edits stay on the form, each pick tagged Submitted, and the answer's row in Answers and Messages lists what it sent. They stay after a reload, and on a closed page they show greyed.
- **Read only while the agent works.** Until the agent replies (a result, a close or a new version) or sets the answer aside, the form is read only and says whether the agent has taken it. Change Answer unlocks it; Submit stays off until you change something.
- **A new version.** If it is the same type of page, it starts from your last answer: picks on items the agent kept unchanged are filled in, with a line saying which version they came from, and everything else starts empty and marked New or Changed. Listing a mock-up's pictures in another order, or choosing another of them for the card, doesn't count as a change. Work you hadn't sent yet wins over this.
- **A page that becomes another type.** The next round can be another kind of page at the same address, so your link, open tab, comments and earlier answers stay. If you have the page open, a line at the top says so, such as "The agent changed this page from Options to Plan." Submit stays off until you press Got It or change something on the form, so a click meant for the old page can't send the new one. The new form starts empty: picks you hadn't sent are gone, and nothing is filled in from an answer you gave on another type. If the page goes back to a type you answered before, the form can start from that answer. If the page changes before your Submit is saved, it says that your answer wasn't saved.
- **What You Had Typed.** Text you had typed (notes, Other text, draft edits, text, numbers and dates) is listed above the new page, each under what it was for and its version. It is never sent by itself, though if you were changing an answer, some of it may be in the answer you sent. Click a text, or its copy icon, to copy all of it; drag across part of it to select just that. The list lasts through reloads and further versions, in this browser only, until you submit the page with it listed, press Dismiss, or the page is closed or deleted.
- **Earlier answers and comments after a change of type.** Each answer's row still lists what you sent on the page as it was. The names come from the version you answered, or are ids once that version is no longer kept (the last 10 are). While the page is the type you answered, they come from the version shown, with ids for items it no longer has. A comment stays on its words or item if the new page still has it, and is Outdated if not, as on any new version.
- **Item ids.** Agents keep an item's id in the next round only while it asks the same thing, so a pick carries only where it still answers.
- **Threads.** When the agent replies to one of your messages, the reply shows right under it in Answers and Messages, indented, marked Agent and with no status: a reply isn't something the agent has to take. The agent's text can hold the same Markdown as summaries. A reply to a comment shows in that comment's card instead, and the comment stays in the Comments index rather than among the messages.
- **Replying back.** Each thread ends with a Reply button. It puts a Replying To chip, quoting the start of the thread's first message, above the message box and moves you there; the button then reads Send Reply, and what you send joins that thread and reaches the agent like any message, naming the thread. Clear on the chip drops it, so the next message stands on its own.
- **Replies out of view.** The page never scrolls or moves your cursor by itself, whatever the agent does. When a reply lands where you can't see it, a pill at the bottom edge of the window says the agent replied (and in how many threads, if more than one). Show takes you to the oldest reply you haven't seen and puts focus on its thread; press it again for the next. For a reply to a comment, Show scrolls to its highlight or its item's marker and opens its card at the reply. While a comment box fills the bottom of a phone-width window, the pill has no Show; it comes back when the box closes. A reply to a comment counts as seen once you can see it in its open card, its row in the Comments index comes into view, or you press Show; an open card that is scrolled away isn't enough. For the answer to an Ask, its row in view doesn't count. The pill goes once you've seen every such reply, by Show or by scrolling there yourself. It isn't a toast: toasts are about other pages.

## Deleting Pages

An agent deletes a page its session owns with `agent-office delete <id>` (`--force` for a work page). It is refused with `answers_pending` while answers for the page are still waiting to be taken. In the browser, every page has a Delete button: its confirm step says how many answers haven't reached the session yet, and those are discarded with the page. A deleted page can't be restored; publishing the same id again starts a new page that continues the old page's version numbers.

## Notifications

When a page starts waiting on you, the service posts a macOS notification titled "Waiting on you", with the page's title as its body. Clicking it opens the page, starting Agent Office first if you quit it. Pages already waiting when the service starts don't notify, and a page notifies again only after it stops waiting and starts again. There is no switch in Agent Office; mute or style them in macOS's own settings.

After the first install, open System Settings › Notifications, find Agent Office (the helper's name there) and switch it on. macOS may never ask, and the helper's posts fail until it is on. If notifications don't show, see [operations.md](operations.md#notifications-dont-show).

Updates post their own notifications (see [Updates](#updates)). Clicking one opens the Agent Office menu ([The Menu Bar](#the-menu-bar)).

- **Update available:** "Agent Office <version> is out. Run agent-office update to install it." Once per version, in Notify mode, and in Install Automatically on a build from source, which never installs on its own.
- **Agent Office updated**, with the version: an automatic install finished and the new build is running.
- **Update held back:** an automatic install's new build failed its check against a copy of your database. That version won't be tried automatically again.
- **Update didn't take:** an automatic install couldn't put the new build in place, or the service came back still on the old build, or a new build (automatic or one you asked for) couldn't start and the previous version was put back. The body gives the `agent-office update --to <version>` command that tries again.
- **Update couldn't start:** a new build failed before serving and couldn't be put back, or it had already moved the database schema. Install a working release by hand ([operations.md](operations.md#when-an-update-doesnt-start)).

An install you start yourself posts none of these, unless its new build couldn't start; the command prints how it went.

## Updates

The service checks for a newer release 2 minutes after it starts and every 6 hours after that; time the Mac spends asleep doesn't count. The Updates section of the [menu bar](#the-menu-bar) shows all of this and changes it; [notifications](#notifications) tell you about new releases, and the CLI does the same from a terminal:

```sh
agent-office update --check       # what's installed, what's out, and how the last install went
agent-office update               # install the release on offer
agent-office update --mode auto   # let updates install on their own
```

`--check` prints one JSON line: the running `version`, the `latest` release found and whether it is `available`, the `mode` and `channel`, the last check's error (`last_error`), the last install (`last_install`, with `from`, `to` and `outcome`), and whether the LaunchAgent plist needs a `service install` (`plist_outdated`).

**Modes.** Notify (`notify`, the default) tells you about a new release. Install Automatically (`auto`) installs it at a quiet moment: no unattended run open and no answer from you for 10 minutes. If an automatic install fails, that version waits for the next check before it is tried again; one whose new build failed its check against your database, couldn't be put in place, or was put back after it couldn't start, isn't tried automatically again. Off (`off`) stops the timed checks and the notifications.

**Turning on Install Automatically.** Install Automatically in the menu, or `agent-office update --mode auto`, shows a dialog on your Mac. Only its Turn On button switches it on; Cancel, or no answer in 60 seconds, leaves the mode as it was. An agent can run the command, and so ask, but only your click turns it on. Switching to `notify` or `off` needs no confirm.

An install restarts the service. Agent sessions and their waits reconnect on their own. For Codex, run [one command](operations.md#update-codexs-skill) after each update; open Agent Office tabs notice too ([below](#open-tabs-after-an-update)). Channels, what each install checks, exit codes and fixing problems are in [operations.md](operations.md#upgrade).

### Open Tabs After an Update

A tab that was open before an update still runs the old version, which may not show everything a newer agent page holds. Once the service is back, the tab checks, and if its own code was replaced it does one of two things:

- **It reloads by itself when nothing of yours can be lost:** when you go to another screen, or while the tab is in the background and you have left nothing in it (nothing typed, picked or clicked, not scrolled, no unseen reply, no line saying the page changed type). An answer still being sent holds it back. It does this once per update.
- **Otherwise it tells you:** "Agent Office was updated. Reload to use the new version." stays under the top bar, with a Reload button, until the tab reloads. Once you have typed or picked anything on the screen, it also warns that text you haven't sent may be lost, even if you have sent it since. Send such text or copy it first; your picks are kept.

An update that changed nothing in the browser does neither.

## Codex Sessions

Codex sessions publish the same pages, and you answer them the same way. The [setup](operations.md#install-the-codex-plugins) is done once, by hand.

**How your answer gets there.** While the agent is working, it arrives after its next step. If the session is idle and open, Agent Office wakes it, usually within about 10 seconds. You'll see a short message from agent-office in the chat, and a new turn that acts on your answer. If the session is closed, your answer waits until you open it again.

**What a wake costs.** One short Codex turn, on your Codex plan. Normally that is one wake for one or more answers: several given in a row go together. There can be more in these cases:

- You answer again after the woken turn has ended. That is a new wake.
- A wake crosses an answer that was just delivered. The extra turn has nothing to do and ends at once.
- Another session takes over the page while your answer waits. That session is woken for it too.
- Codex fails just as it takes the message. Agent Office may then send it again, up to three times, and more if the service restarts in between. This is rare.

An answer the agent doesn't pick up is never sent again and again. There is no switch for waking yet.

**To stop it for one chat,** archive it or quit Codex: a closed chat is never woken. If you open it again, a waiting answer wakes it. Interrupting a running turn also holds wakes until your next message. Removing the hooks plugin stops it only for chats that have never run the hooks.

**What "Idle, not listening" means for a Codex session.** An answer wouldn't reach it now, for one of these reasons:

- **It is closed.** Codex may close a chat about a minute after you click to another one. Open it again. A waiting answer then arrives within about 45 seconds. With none waiting, Codex says nothing until the next turn, so reload the page to see "Idle".
- **You interrupted its last turn.** Your answers go with your next message.
- **Codex doesn't run agent-office's hooks in it,** usually because you haven't [trusted them](operations.md#install-the-codex-plugins) yet.
- **You set `CODEX_HOME` to another folder.** Agent Office wakes only sessions that keep their records in `~/.codex` ([why](operations.md#a-codex-session-doesnt-get-its-answers)). Your answers still arrive while the session works, and with your next message.
- **An answer has waited for two minutes,** so something went wrong with the wake.

Sending the session a message brings your answers in all of these but the third. More causes are in [Troubleshooting](operations.md#a-codex-session-doesnt-get-its-answers). "Idle" alone means that the session is open and Agent Office would wake it. If it can't for a reason it hasn't noticed yet, the page says so about two and a half minutes after you answer.

**What doesn't work in Codex yet.** [Unattended Reopen](#unattended-reopen), and a button that opens the page's session. [Reconnecting](#reconnecting-your-sessions) isn't needed there.

**One app started from the other.** If Codex was started from a Claude Code session, or the other way round, and a command says it can't tell which session it runs in, the agent adds `--host codex` or `--host claude-code` to it.

## Reconnecting Your Sessions

This is for Claude Code sessions. Codex sessions have nothing to reconnect.

An open session hears about your answers through a wait it keeps running in the background. Restarting the Claude desktop app stops those waits, and a session starts a new one only when it next runs. Until then your answers are kept, but the session doesn't know about them. To get your sessions listening again, tell any session in the desktop app:

> Reconnect my sessions.

Just after an update, ask a new session, or run `/reload-plugins` in the one you ask first: a session that was already open doesn't know the steps yet.

It messages each session that has an open page or an undelivered answer and nothing listening. The message asks that session to act on any answers it is given and start its wait again, which takes one turn there. It doesn't pick up work that was stopped or cut off; tell that session yourself if you want it to carry on. About a minute later, the session you asked checks who is listening and reports by name. Reports count as open until they are closed. A checks page counts only while a step is pending or running, and the Work Status board alone never does.

Nothing runs by itself: no session is messaged until you ask, and none is opened, started or unarchived for you.

| In the Report | What It Means | What to Do |
|---|---|---|
| Listening again, or nothing left to wait for | Your answers reach it as usual | Nothing |
| Still working | It got the message and its turn is still going | Nothing |
| Didn't respond | The message went out, but nothing is listening yet; the app may be holding it for your approval | Open the session and send it any message |
| Not reached | It wasn't messaged, the message failed, or it reached another conversation; the report gives its pages and the reason | See below |
| New on the list | It went quiet after the first check | Ask again |

For most sessions it couldn't reach, open the session and send it any message. That hands over your answers and gets its wait started again. By reason:

- **It runs in a terminal, or has no known desktop session** (`no_address`). The app can't message terminal sessions, so type any message in its terminal. If you closed that terminal, resume the conversation with `claude --resume` in its folder and send it a message, or [delete its pages](#deleting-pages) if you no longer need them. A desktop session that hasn't run since Agent Office began recording where to reach it shows this too; after one message from you, the next reconnect can reach it.
- **It is waiting for you in the app.** Answer its question there, and it carries on.
- **It is working.** If its turn is still going, leave it; it is reminded to start its wait when the turn ends. The app also shows a session as working when only something it left in the background is running, such as a dev server. If its turn is over, send it any message.
- **It isn't running, or is archived.** Open the ones you care about and send each a message. The rest keep their answers until you do.
- **Its desktop session now holds another conversation** (`moved_on`), usually because you cleared it. The new conversation can't see the old one's pages or get their answers. If you still need something from an old page, tell the new conversation what it was about, ask for a new page and answer there. Then [delete the old pages](#deleting-pages). If you find the conversation that made the pages still there, send it any message instead.
- **The app doesn't list it.** You may have deleted it. If you still need something from its pages, tell another session what they were about and ask for a new page. Then delete the old ones.

If the app's own session tools are missing, nothing is sent and every session is reported as not reached.

## Keep Questions on Pages

Off by default. While it's on, an agent can't ask you something through its app's own question cards: Claude Code's cards and its desktop app's end-of-turn box, and Codex's questions. It is told to ask on a page instead, even for a single yes or no, and to give you the link.

**Switching it.** Choose Keep Questions on Pages in the Agent Office menu in the menu bar. It is checked while it's on, and nothing asks you to confirm. Settings, linked from the header, shows On or Off but doesn't change it. Agents have no command that changes it. After you switch it off nothing is refused, but a session that started while it was on may keep asking on pages. Tell it to stop, or start a new session.

**What it refuses.** In Claude Code, every question card, and an end-of-turn box that holds a question or buttons, such as Commit or Create PR. A box with only a recap still shows, so you still see what was done. In Codex, every question the agent asks with its question tool, whether it waits for your answer or not; Codex shows "Blocked by hook" with the reason. It works once you have approved agent-office's hooks in Codex. A subagent's question is refused too, and it is told to hand the question back to the agent that started it. When a session starts, its agent is also told that questions to you go on pages.

**What still gets through.**

- **A question written as text,** in an ordinary chat message or in the end-of-turn recap. Neither is checked.
- **Plan approvals and permission prompts.** They are left alone, because refusing one would block the work.
- **Claude Code sessions nobody attends,** such as `claude -p` or an unattended run. Nothing is refused there. Codex doesn't tell its hooks whether anyone attends, so a question in `codex exec` is refused like any other. If such a run may need to ask you something, switch the setting off first, or tell the agent in its instructions what to do without an answer.
- **Any question while Agent Office can't be reached,** or takes more than 3 seconds to answer. The card or box then shows as usual, so an agent always has a way to ask you.
- **A question from an MCP server,** which the server asks and not the agent.

**Sessions already open.** A Claude Code session that was open when you updated to the version that brought this refuses nothing until you run `/reload-plugins` in it. New sessions need nothing. In Codex, approve agent-office's hooks once, under Settings > Hooks in the app or with `/hooks` in the CLI, then start a new session.

## Unattended Reopen

Off by default. When it's on, the service can reopen a Claude Code session that has closed and hand it your answers, so the work goes on without you watching.

**Turning it on.** Choose Unattended Reopen in the Agent Office menu in the menu bar. A macOS dialog asks you to confirm; only its Turn On button switches the setting on, and it gives up after 60 seconds. While the dialog is up, the menu item reads "Confirm on Your Mac…". The item is checked while the setting is on; choose it again to turn it off, which needs no confirm. Off stops new runs but doesn't end one already going.

**Settings.** Settings, linked from the header, shows the setting but doesn't change it: "On since" the day it was last turned on, or "Off", and a reminder that it is changed from the menu.

**What starts a run.** An answer, message or comment you make in the browser after turning the setting on, on a page the agent published with `--request-unattended`. A plain comment, or a reply in its thread, starts nothing while the page is still in Waiting on You: it goes along with the run your Submit starts, so you can comment as you read. That holds for a question in a comment too. An Ask from before the page had one button, and a reply in its thread, can start one at any time. Only answers sent on a version that asked for unattended reopen count; a publish without the request withdraws them all. Agents are told to ask for that only where no answer leads to an outside write. Answers made by agents, answers on pages that didn't ask, and answers made before the setting went on never start a run. The session must have run the plugin's hooks before, must have ended its process (a session still open, in a terminal or the app, gets answers through its hooks and `wait` instead), and its transcript must have been quiet for 20 seconds. The check for an open process reads Claude Code's `sessions` folder in the session's config folder (`~/.claude` unless `CLAUDE_CONFIG_DIR` names another); if that folder is missing, the run is held back and checked again every 30 seconds rather than started.

**What a run may do.** The run is `claude --resume <session> --print --permission-mode dontAsk --allowedTools "Bash(agent-office:*)"`, started in the session's project folder with the `PATH` its hooks reported. It can use the `agent-office` CLI and whatever your Claude Code allow rules already permit; anything that would need your approval is refused, never asked. Its first message tells it to do what the answers ask, show the result on the page, answer a question in its thread without changing anything for it, leave outside writes (pushes, pull requests, work items, chat, cloud changes) for you, and end its turn. That is an instruction, not a lock: your allow rules are the real limit.

**Limits.** At most 8 answers per run, 2 runs at once, and one start per session every 5 minutes. A run is stopped after 15 minutes. An answer whose runs failed or ran out of time 3 times is set aside. Don't open a session in the app while its run is going: both would write to one transcript.

**Stop.** While a run is going, its page shows a banner with a Stop button. Stop ends the run's processes and sets aside the answers it started with and any still waiting for the session that were made before the Stop, including ones the run had picked up but not yet finished. Answers the run already finished stay finished. The stopped run takes nothing more, and answers made after the Stop can start a new run once it has ended. The run's guards step by step are in [architecture/flows.md](architecture/flows.md#unattended-reopen).

## Removing a Paired Browser

There is no sign-out yet. A session is removed from the store by hand, which signs that browser out on its next request (it shows Not Paired). The store keeps only a hash of each session's token, with when it was made and last used, so sessions can't be told apart by browser: list them, then delete by last use, or delete them all and pair again with `agent-office open`.

```sh
db=~/"Library/Application Support/agent-office/agent-office.sqlite"   # or $AGENT_OFFICE_HOME/agent-office.sqlite
sqlite3 "$db" "SELECT rowid, datetime(created_ms/1000, 'unixepoch', 'localtime'), datetime(last_seen_ms/1000, 'unixepoch', 'localtime') FROM browser_sessions ORDER BY last_seen_ms DESC;"
sqlite3 "$db" "DELETE FROM browser_sessions WHERE rowid = <rowid>;"   # or: DELETE FROM browser_sessions;
```

The service can stay running while you do this. Clearing the browser's site data for `127.0.0.1` removes its cookie too, but leaves the session in the store until it has been idle for 30 days.
