## ADDED Requirements

### Requirement: Skill Tells a Question From Feedback
The skill SHALL say, of a comment without `ask`, to tell from its words what it wants: answer a question in its thread and change nothing because of it; act on feedback within the work the page is about and nothing beyond it, and say in its thread what was done; and where it could be either, answer, say what would change, and ask before changing it.

#### Scenario: Read by its words (`skill_tells_a_question_from_feedback`)
- **WHEN** a test reads the Answer Rules in `plugin/skills/agent-office/SKILL.md`
- **THEN** they contain `A question:`, `Feedback:` and `could be either`, and the skill nowhere says that a comment without `ask` is always feedback

## MODIFIED Requirements

### Requirement: Skill Covers Comments and Asks
The skill SHALL say: any page can be commented on, and the anchor's `item` and `part` say what the comment is on; answer one with `ask` in its thread and change nothing because of it, in a reopened run too; read a plain one as "Skill Tells a Question From Feedback" says; neither is a yes to an outward write or anything else consequential; one on an older version is not stale; reply rather than publish per comment while the page awaits an answer.

#### Scenario: Comment rules (`skill_covers_comments_and_asks`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `"ask"`, `change nothing`, `"item"`, `"part"`, `not stale` and `rather than publishing`, each item kind of the anchor table, and each rule in its own section

### Requirement: Skill Covers Comments Around a Submit
The skill SHALL say: take until none are held, and read the comments before acting on the Submit; where one contradicts it, hold back that part, say so in its thread, do the rest and ask about that part in the next round, while a question or an Ask holds nothing back; messages and comments never close a question page; and keep a page where you replied in a thread since the owner last wrote to you, whatever else says to delete it, since that deletes the reply.

#### Scenario: Around a Submit (`skill_covers_comments_around_a_submit`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** Answer Rules contains `until none are held`, `before acting on the Submit`, `hold back that part`, `in the next round`, `A question or an Ask holds nothing back` and `never close a question page`, and Remove Pages When Done contains `where you replied in a thread since the owner last wrote to you`, `deleting it deletes your reply` and `Once they write again, delete it if it's done`
