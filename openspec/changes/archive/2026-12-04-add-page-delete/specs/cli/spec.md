# Spec Delta: CLI

## ADDED Requirements

### Requirement: Delete Command
`agent-office delete <id> [--force]` SHALL delete the page for the session found by Context Discovery and print `{"id", "last_version"}`. `--force` SHALL be sent as `force` and is needed only for work pages. A page id outside `[a-z0-9-]{1,64}` SHALL exit 2 before any request. A refusal (`not_found`, `not_owner`, `protected`, `answers_pending`) SHALL exit 3 with `{code, detail}` on stderr. The command SHALL have no way to discard Held answers.

#### Scenario: Delete prints the last version (`delete_prints_id_and_last_version`)
- **WHEN** an agent publishes a page twice and then runs `agent-office delete <id>`
- **THEN** it prints `{"id": "<id>", "last_version": 2}`, exits 0, and the page is gone

#### Scenario: Held answers refuse the delete (`delete_with_held_answer_exits_3`)
- **WHEN** the page has a Held answer and `agent-office delete <id>` runs
- **THEN** it exits 3 with `answers_pending` on stderr, and after `agent-office take` the same delete succeeds

#### Scenario: Work page needs force (`delete_work_page_without_force_exits_3`)
- **WHEN** `agent-office delete` runs on the session's work page without `--force`, then with it
- **THEN** the first exits 3 with `protected` and the second exits 0

#### Scenario: Bad id (`delete_bad_page_id_exits_2`)
- **WHEN** `agent-office delete 'Bad Id'` runs
- **THEN** it exits 2 and sends nothing
