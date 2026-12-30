## ADDED Requirements

### Requirement: Pull Requests Run the Suites on Linux
Every pull request SHALL run, on a Linux runner, each test command that `docs/development.md` lists, except the Mac app's Swift tests and the third-party notices check. A failed command SHALL fail the check without keeping the later ones from running. The check SHALL hold no secret and only read the repo, and a newer push to the same pull request SHALL replace a run in progress. A Rust or browser test that can't run on Linux SHALL say why where it is ignored or skipped.

#### Scenario: Every Linux suite runs (`workflow_pr_runs_every_linux_suite`)
- **WHEN** a test command is added to the table in `docs/development.md` and not to `pr.yml`
- **THEN** `scripts/release/test.sh` fails and names the command

#### Scenario: The check can't be weakened unnoticed (`workflow_pr_guard_refuses_a_weaker_check`)
- **WHEN** `pr.yml` is changed so that some pull requests don't start it, its one job has another name or runner, or a step can be skipped or can fail quietly
- **THEN** `scripts/release/test.sh` fails

#### Scenario: A stray `only` (`forbidOnly` in `web/playwright.config.ts`)
- **WHEN** a browser test is left marked `only` and the suite runs on GitHub
- **THEN** the suite fails instead of running that test alone

#### Scenario: No secret near a pull request (`workflow_pr_holds_no_secret`)
- **WHEN** the pull request workflow runs, also for a pull request from a fork
- **THEN** it names no secret and no environment, its token can only read the repo, and its actions are the ones `release.yml` pins
