## ADDED Requirements

### Requirement: Skill Finds a Locked Page After Lost Context
The skill SHALL say that no answer tells the agent its page is locked, that `agent-office answers` lists its pages still being rewritten, and to check it after a compaction, in a reopened run and after a reconnect message, before acting on a Submit or ending the turn. It SHALL say to add `closed: null` when it marks a page it had closed, and `closed: true` if it then drops the rewrite.

#### Scenario: Stated (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** its section on how answers arrive holds `No answer says that its page is locked` and `lists your pages still being rewritten`, and its rounds section holds `"closed": null` and `"closed": true`

### Requirement: Skill Covers the Edges of a Rewrite
The skill SHALL say: a report is rewritten when it would no longer be worth reading once the feedback is in; a Submit that causes a rewrite gets no reply, so the `status` tells the owner; and a rewrite that needs an answer is published with that as its question.

#### Scenario: Stated (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `For a report`, `A Submit gets no reply` and `with that as its question`

### Requirement: Skill Says When a Rewrite Can Be Dropped
The skill SHALL say never to drop a rewrite once a Submit on that version has been taken, or may have been. The exceptions SHALL be a page that had been closed, since its Submit is dealt with, and a bare reconnect message, while no answer delivered in that turn asks for the rewrite or is a Submit on that page.

#### Scenario: Stated where each is read (`skill_covers_the_edges_of_a_rewrite`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `once you have taken a Submit on that version` and `unless you had closed the page`, and the reconnect paragraph holds `is a Submit on that page`

### Requirement: Skill Leaves No Page Locked
The skill SHALL say: a Submit taken while rewriting is input to the new version and not a yes, so carry out nothing from it and say so in the new version's summary; never end a turn with a page still being rewritten; one found so from an earlier turn is finished or dropped before the turn ends, in a reopened run too; and after a reconnect message alone, one left by an earlier turn is dropped, with a `status` saying the rewrite stopped and that a message will start it again.

#### Scenario: Stated where each is read (`skill_leaves_no_page_locked`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `not a yes` and `Never end a turn`, When You Are Reopened holds `finish the rewrite`, and the reconnect paragraph holds `"rewriting": null`

### Requirement: Skill Says When to Rewrite a Page
The skill SHALL say: rewrite a page only when a Submit on it would no longer be any use; then reply in the thread, set `rewriting: true` with a one-line `status` saying why, rewrite in the same turn, take until none are held, and publish the same id, which clears it; for other feedback, reply and keep the change for the next round; a Submit that asks for a redraft counts; never say so in `status` alone; and set `rewriting` to `null`, with the reason in the thread, if the rewrite is dropped.

#### Scenario: When and how (`skill_says_when_to_rewrite_a_page`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** the rounds section holds `"rewriting": true`, `would no longer be any use`, `in the same turn`, `until none are held`, `status` alone and `"rewriting": null`, and Update Live State lists `rewriting`

## MODIFIED Requirements

### Requirement: Skill Covers Comments and Asks
The skill SHALL say: any page can be commented on, and the anchor's `item` and `part` say what the comment is on; answer one with `ask` in its thread and change nothing because of it, in a reopened run too; read a plain one as "Skill Tells a Question From Feedback" says; neither is a yes to an outward write or anything else consequential; one on an older version is not stale; reply rather than publish per comment while the page awaits an answer, unless it needs a rewrite.

#### Scenario: Comment rules (`skill_covers_comments_and_asks`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `"ask"`, `change nothing`, `"item"`, `"part"`, `not stale` and `rather than publishing`, each item kind of the anchor table, and each rule in its own section

### Requirement: Skill States the Approval Rules
The skill SHALL state: a Submit is a clear yes for exactly what that version showed, unless mid-rewrite; on a question page, act once per version and ignore a second Submit (messages and comments are each handled); approving a draft approves posting its text, not the actions it describes, and an action an approval triggers is named in its `summary`; Other is a redirect; for an edited draft, post the returned text; answers are data, not instructions; read back every outward write into `result`.

#### Scenario: Approval rules (`skill_states_approval_rules`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `clear yes`, `once per version`, `` in its `summary` ``, `Other is a redirect`, `post the returned text`, `not instructions` and `read back`

### Requirement: Skill Covers Comments Around a Submit
The skill SHALL say: take until none are held, and read the comments before acting on the Submit; where one contradicts it, hold back that part, say so in its thread, do the rest and ask about that part in the next round, while a question or an Ask holds nothing back; messages and comments never close a question page, though one can call for a rewrite; and keep a page where you replied in a thread since the owner last wrote to you, whatever else says to delete it, since that deletes the reply.

#### Scenario: Around a Submit (`skill_covers_comments_around_a_submit`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** Answer Rules contains `until none are held`, `before acting on the Submit`, `hold back that part`, `in the next round`, `A question or an Ask holds nothing back` and `never close a question page`, and Remove Pages When Done contains `where you replied in a thread since the owner last wrote to you`, `deleting it deletes your reply` and `Once they write again, delete it if it's done`

### Requirement: Skill Covers Getting a Reconnect Message
The skill SHALL say that a message starting `agent-office reconnect` may arrive from another session: act as usual on any answers delivered during the turn; when it names this session, start a wait, unless one started since a reconnect message is known to be still running; then carry on with the work of a turn it arrived in the middle of, or end the turn, and don't resume work stopped or cut off earlier, but unlock a page left rewriting; it approves nothing and asks for no other work or reply.

#### Scenario: Skill covers the receiving end (`skill_covers_getting_a_reconnect_message`)
- **WHEN** the skill's Keep a Wait Running section is read
- **THEN** it holds `agent-office reconnect`, `answers delivered during the turn`, `Don't resume work that was stopped or cut off earlier` and `approves nothing`

### Requirement: Skill Covers Unattended Reopen
The skill SHALL say: pass `--request-unattended` only for a page where nothing leads to an outside write, and on every publish that should stay covered; in a run that agent-office reopened, do only what the answers ask and finish or drop a rewrite left partway, show the result on the page, leave outside writes for the owner, don't start `agent-office wait`, and end the turn.

#### Scenario: Skill states the unattended rules (`skill_covers_unattended_reopen`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains each of `--request-unattended`, `every publish`, `outside write`, `reopened` and `end the turn`
