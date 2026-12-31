---
version: alpha
name: Agent Office
description: >-
  Blueprint: a calm, drafting-table look for a local tool where coding agents
  put decisions in front of you as pages. Cool blue-grey surfaces, indigo for
  action, amber for anything waiting on you or an answer that is stuck, a deep
  navy top bar. Light and dark follow the system setting.
colors:
  primary: "{colors.light.primary}"
  light:
    bg: "#EDF1F7"
    surface: "#FFFFFF"
    stripe: "#E3E9F2"
    stripe-hover: "#D9E1EE"
    line: "#C9D2E0"
    control: "#72809B"
    ink: "#0D1626"
    muted: "#435069"
    primary: "#3436C9"
    on-primary: "#FFFFFF"
    waiting: "#A84B00"
    on-waiting: "#FFFFFF"
    working: "#17803D"
    on-working: "#FFFFFF"
    danger: "#B42318"
    on-danger: "#FFFFFF"
    highlight: "#FFE08A"
    caution: "#725F00"
    alert: "#FBBE4E"
    on-alert: "#0D1626"
    diff-added: "#FBFFFB"
    diff-removed: "#FFFEFE"
    change-added: "#CDF2D8"
    change-removed: "#FBD5D5"
    bar: "#16204A"
    on-bar: "#EDF1F7"
    bar-waiting: "#FBBE4E"
    mark: "#8C90FF"
    scrim: "rgb(13 22 38 / 45%)"
    series-1: "#257DE0"
    series-2: "#D9581A"
    series-3: "#00967A"
    series-4: "#B98200"
    series-5: "#D6508C"
    series-6: "#008A17"
    series-7: "#6A4CE2"
    series-8: "#E03A3B"
  dark:
    bg: "#0B111E"
    surface: "#111A2B"
    stripe: "#1A263C"
    stripe-hover: "#22304A"
    line: "#26324A"
    control: "#6B7A99"
    ink: "#E7EDF8"
    muted: "#A6B3CB"
    primary: "#A5ADFF"
    on-primary: "#0B111E"
    waiting: "#FBBE4E"
    on-waiting: "#0D1626"
    working: "#6EE29A"
    on-working: "#0B111E"
    danger: "#FF8B80"
    on-danger: "#0B111E"
    highlight: "#4A3800"
    caution: "#F0E68C"
    alert: "#FBBE4E"
    on-alert: "#0D1626"
    diff-added: "#122C21"
    diff-removed: "#3A1820"
    change-added: "#17452E"
    change-removed: "#57202B"
    bar: "#070B14"
    on-bar: "#E7EDF8"
    bar-waiting: "#FBBE4E"
    mark: "#8C90FF"
    scrim: "rgb(0 0 0 / 60%)"
    series-1: "#338CED"
    series-2: "#E76624"
    series-3: "#00A888"
    series-4: "#D28E05"
    series-5: "#E24D8B"
    series-6: "#0AAC23"
    series-7: "#9887EF"
    series-8: "#EB6263"
typography:
  label-sm:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 12px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 0.05em
  body-sm:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 13px
    fontWeight: 400
    lineHeight: 18px
  body-md:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 15px
    fontWeight: 400
    lineHeight: 22px
  row-title:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 15px
    fontWeight: 560
    lineHeight: 22px
  title-sm:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 16px
    fontWeight: 650
    lineHeight: 22px
  title-md:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 20px
    fontWeight: 700
    lineHeight: 28px
  title-lg:
    fontFamily: system-ui, -apple-system, sans-serif
    fontSize: 28px
    fontWeight: 750
    lineHeight: 34px
rounded:
  sm: 4px
  md: 6px
  lg: 10px
  full: 999px
spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  2xl: 32px
  content-max: 64rem
  content-max-wide: 80rem
  content-max-wider: 100rem
  text-max: 64rem
components:
  page:
    backgroundColor: "{colors.light.bg}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-md}"
  page-dark:
    backgroundColor: "{colors.dark.bg}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-md}"
  page-link:
    backgroundColor: "{colors.light.bg}"
    textColor: "{colors.light.primary}"
  page-link-dark:
    backgroundColor: "{colors.dark.bg}"
    textColor: "{colors.dark.primary}"
  top-bar:
    backgroundColor: "{colors.light.bar}"
    textColor: "{colors.light.on-bar}"
    height: 52px
  top-bar-dark:
    backgroundColor: "{colors.dark.bar}"
    textColor: "{colors.dark.on-bar}"
    height: 52px
  top-bar-waiting-count:
    backgroundColor: "{colors.light.bar}"
    textColor: "{colors.light.bar-waiting}"
    typography: "{typography.label-sm}"
  top-bar-waiting-count-dark:
    backgroundColor: "{colors.dark.bar}"
    textColor: "{colors.dark.bar-waiting}"
    typography: "{typography.label-sm}"
  top-bar-mark:
    backgroundColor: "{colors.light.mark}"
    height: 2px
  top-bar-mark-dark:
    backgroundColor: "{colors.dark.mark}"
    height: 2px
  focus-ring:
    backgroundColor: "{colors.light.primary}"
    width: 2px
  focus-ring-dark:
    backgroundColor: "{colors.dark.primary}"
    width: 2px
  button-primary:
    backgroundColor: "{colors.light.primary}"
    textColor: "{colors.light.on-primary}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px
  button-primary-dark:
    backgroundColor: "{colors.dark.primary}"
    textColor: "{colors.dark.on-primary}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px
  button-secondary:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px
  button-secondary-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px
  button-danger:
    backgroundColor: "{colors.light.danger}"
    textColor: "{colors.light.on-danger}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px
  button-danger-dark:
    backgroundColor: "{colors.dark.danger}"
    textColor: "{colors.dark.on-danger}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.md}"
    padding: 8px
  icon-button:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    rounded: "{rounded.sm}"
    size: 32px
  icon-button-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    rounded: "{rounded.sm}"
    size: 32px
  control-edge:
    backgroundColor: "{colors.light.control}"
    width: 1px
  control-edge-dark:
    backgroundColor: "{colors.dark.control}"
    width: 1px
  input:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-md}"
    rounded: "{rounded.md}"
    padding: 8px
  input-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-md}"
    rounded: "{rounded.md}"
    padding: 8px
  list-heading:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.muted}"
    typography: "{typography.label-sm}"
  list-heading-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.muted}"
    typography: "{typography.label-sm}"
  list-row:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.row-title}"
    height: 2.5rem
  list-row-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.row-title}"
    height: 2.5rem
  list-row-striped:
    backgroundColor: "{colors.light.stripe}"
    textColor: "{colors.light.ink}"
    height: 2.5rem
  list-row-striped-dark:
    backgroundColor: "{colors.dark.stripe}"
    textColor: "{colors.dark.ink}"
    height: 2.5rem
  list-row-hover:
    backgroundColor: "{colors.light.stripe-hover}"
    textColor: "{colors.light.ink}"
    height: 2.5rem
  list-row-hover-dark:
    backgroundColor: "{colors.dark.stripe-hover}"
    textColor: "{colors.dark.ink}"
    height: 2.5rem
  list-row-meta:
    backgroundColor: "{colors.light.stripe}"
    textColor: "{colors.light.muted}"
    typography: "{typography.body-sm}"
  list-row-meta-dark:
    backgroundColor: "{colors.dark.stripe}"
    textColor: "{colors.dark.muted}"
    typography: "{typography.body-sm}"
  list-row-waiting-edge:
    backgroundColor: "{colors.light.waiting}"
    width: 3px
  list-row-waiting-edge-dark:
    backgroundColor: "{colors.dark.waiting}"
    width: 3px
  list-divider:
    backgroundColor: "{colors.light.line}"
    height: 1px
  list-divider-dark:
    backgroundColor: "{colors.dark.line}"
    height: 1px
  pill-waiting:
    backgroundColor: "{colors.light.waiting}"
    textColor: "{colors.light.on-waiting}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  pill-waiting-dark:
    backgroundColor: "{colors.dark.waiting}"
    textColor: "{colors.dark.on-waiting}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  pill-closed:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.muted}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  pill-closed-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.muted}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  badge-success:
    backgroundColor: "{colors.light.working}"
    textColor: "{colors.light.on-working}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  badge-success-dark:
    backgroundColor: "{colors.dark.working}"
    textColor: "{colors.dark.on-working}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  badge-failure:
    backgroundColor: "{colors.light.danger}"
    textColor: "{colors.light.on-danger}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  badge-failure-dark:
    backgroundColor: "{colors.dark.danger}"
    textColor: "{colors.dark.on-danger}"
    typography: "{typography.label-sm}"
    rounded: "{rounded.full}"
  agent-dot-working:
    backgroundColor: "{colors.light.working}"
    size: 8px
    rounded: "{rounded.full}"
  agent-dot-working-dark:
    backgroundColor: "{colors.dark.working}"
    size: 8px
    rounded: "{rounded.full}"
  agent-warning:
    backgroundColor: "{colors.light.alert}"
    textColor: "{colors.light.on-alert}"
    size: 12px
  agent-warning-dark:
    backgroundColor: "{colors.dark.alert}"
    textColor: "{colors.dark.on-alert}"
    size: 12px
  tooltip:
    backgroundColor: "{colors.light.ink}"
    textColor: "{colors.light.surface}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.sm}"
    padding: 4px
  tooltip-dark:
    backgroundColor: "{colors.dark.ink}"
    textColor: "{colors.dark.surface}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.sm}"
    padding: 4px
  page-card:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: 16px
    width: 26rem
  page-card-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: 16px
    width: 26rem
  page-tile:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: 12px
    width: 19rem
  page-tile-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: 12px
    width: 19rem
  dialog:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-md}"
    rounded: "{rounded.lg}"
    padding: 24px
  dialog-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-md}"
    rounded: "{rounded.lg}"
    padding: 24px
  dialog-backdrop:
    backgroundColor: "{colors.light.scrim}"
  dialog-backdrop-dark:
    backgroundColor: "{colors.dark.scrim}"
  toast:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: 12px
  toast-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.ink}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.lg}"
    padding: 12px
  banner-error:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.danger}"
    typography: "{typography.body-md}"
    rounded: "{rounded.md}"
    padding: 12px
  banner-error-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.danger}"
    typography: "{typography.body-md}"
    rounded: "{rounded.md}"
    padding: 12px
  callout-info:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.primary}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 12px
  callout-info-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.primary}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 12px
  callout-warning:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.caution}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 12px
  callout-warning-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.caution}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 12px
  callout-risk:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.danger}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 12px
  callout-risk-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.danger}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 12px
  report-highlight:
    backgroundColor: "{colors.light.highlight}"
    textColor: "{colors.light.ink}"
  report-highlight-dark:
    backgroundColor: "{colors.dark.highlight}"
    textColor: "{colors.dark.ink}"
  chart:
    backgroundColor: "{colors.light.surface}"
    textColor: "{colors.light.muted}"
    typography: "{typography.label-sm}"
  chart-dark:
    backgroundColor: "{colors.dark.surface}"
    textColor: "{colors.dark.muted}"
    typography: "{typography.label-sm}"
  diff-row-added:
    backgroundColor: "{colors.light.diff-added}"
    textColor: "{colors.light.ink}"
  diff-row-added-dark:
    backgroundColor: "{colors.dark.diff-added}"
    textColor: "{colors.dark.ink}"
  diff-row-removed:
    backgroundColor: "{colors.light.diff-removed}"
    textColor: "{colors.light.ink}"
  diff-row-removed-dark:
    backgroundColor: "{colors.dark.diff-removed}"
    textColor: "{colors.dark.ink}"
  rendered-word-added:
    backgroundColor: "{colors.light.change-added}"
    textColor: "{colors.light.ink}"
  rendered-word-added-dark:
    backgroundColor: "{colors.dark.change-added}"
    textColor: "{colors.dark.ink}"
  rendered-word-removed:
    backgroundColor: "{colors.light.change-removed}"
    textColor: "{colors.light.ink}"
  rendered-word-removed-dark:
    backgroundColor: "{colors.dark.change-removed}"
    textColor: "{colors.dark.ink}"
  skeleton-block:
    backgroundColor: "{colors.light.stripe}"
    rounded: "{rounded.sm}"
    height: 12px
  skeleton-block-dark:
    backgroundColor: "{colors.dark.stripe}"
    rounded: "{rounded.sm}"
    height: 12px
  app-icon:
    backgroundColor: "{colors.light.bar}"
    size: 64px
---

# Agent Office Visual Design System

The visual identity of agent-office, called **Blueprint**. The front matter above holds the tokens; this text says how to use them. `web/src/theme.css` mirrors every colour as a CSS custom property, and `web/src/design/tokens.test.ts` keeps the two equal and checks contrast. Change a token here first, then in `theme.css`, then run `pnpm --dir web test` and `pnpm --dir web design:lint`.

## Overview

Agent-office is a desk where coding agents leave pages for one person: options to pick from, decisions to make, plans and drafts to review, checks to watch, reports to read. The person comes back to it between other work, often hours later, and needs to see at a glance what is waiting on them.

Blueprint is meant to feel like a drafting table: precise, quiet and well lit. It is a working tool, not a showcase.

- **Calm by default.** Cool blue-grey surfaces and one indigo accent. Nothing moves or flashes on its own, with one exception the owner chose: the Cards layout keeps its grid current while the pointer rests on it, so its tiles slide to their new places instead of jumping (see Motion).
- **Waiting is the loudest thing.** Amber is reserved for work that needs the person: the Waiting pill, the edge of a waiting row, the count in the top bar. Its yellow also marks an answer that is stuck because its session isn't listening, which needs the person too.
- **Definition over decoration.** Firm lines, striped rows and real contrast do the work that shadows and gradients do elsewhere.
- **Dense but readable.** A laptop screen should show a full list without scrolling much; every field sits in a fixed column so the eye can run down it.
- **The person drives.** Nothing an agent does opens a dialog, moves focus (beyond putting back focus a change dropped), scrolls or changes the route. Cards, dialogs and the finder open only from the person's own pointer, key or click.

Light and dark follow the system setting; there is no switch in the app.

## Colors

Every colour comes in a light and a dark value, in `colors.light` and `colors.dark`. The mode-free `primary` at the top names the brand's key colour (Blueprint indigo, the light value) for tools that want a single accent. In CSS each token is `--ao-<name>` (for example `--ao-surface`), with light values on `:root` and dark values under `prefers-color-scheme: dark`. No stylesheet or component style names a raw colour, except the code colours below.

**Grounds**

- **Background (`bg`):** a pale blue-grey in light, near-black navy in dark. The page itself.
- **Surface (`surface`):** white in light, deep navy in dark. Lists, cards, dialogs, inputs.
- **Stripe (`stripe`) and Stripe Hover (`stripe-hover`):** every second row, and any row under the pointer.
- **Line (`line`):** row dividers and card edges. Decorative only; never the sole edge of a control.
- **Control (`control`):** the edge of inputs, selects and icon buttons. It meets 3:1 on every ground so a control is findable without its label.

**Text**

- **Ink (`ink`):** body text and icons.
- **Muted (`muted`):** secondary text, column headings, ages, repo labels. Still AA on every ground, including striped and hovered rows.

**Roles**

- **Primary (`primary`), with On Primary (`on-primary`):** links, primary buttons, the focus ring, a pressed pin.
- **Waiting (`waiting`), with On Waiting (`on-waiting`):** the Waiting pill, the waiting row's edge, Held and Closed status badges.
- **Working (`working`), with On Working (`on-working`):** the agent-working dot and success badges such as Passed.
- **Danger (`danger`), with On Danger (`on-danger`):** the Delete confirm button, errors and failure badges. In dark, text on danger is dark, because white on the light coral is too faint.
- **Highlight (`highlight`):** a solid amber wash behind `mark` text and comment highlights. Text under a comment highlight draws in `ink`, code included, since the code colours aren't checked on it.
- **Caution (`caution`):** a dark olive-gold in light, a pale khaki in dark: the `warning` callout only. Its hue sits clear of the waiting amber in both modes, so a warning never reads as "waiting on you".
- **Alert (`alert`), with On Alert (`on-alert`):** the warning on an agent's icon when an answer is stuck, and nothing else. A yellow triangle with a dark outline, the same in both modes: the outline sets it off on light grounds, the yellow on dark ones. In dark, `alert` is the same yellow as `waiting`, so there the triangle and its words tell them apart.

**Top bar**

- **Bar (`bar`) and On Bar (`on-bar`):** the top bar is deep navy in both modes, with pale text and icons.
- **Bar Waiting (`bar-waiting`):** the waiting count in the top bar; the ordinary `waiting` amber is too dark on the light-mode bar.
- **Mark (`mark`):** a soft violet-indigo for the active nav underline, the brand mark and the focus ring inside the top bar, where `primary` would vanish.

**Scrim (`scrim`):** the translucent backdrop behind a modal dialog.

**Diff tints (`diff-added`, `diff-removed`):** the grounds of added and removed rows in a diff view (add-code-blocks D12). Every code colour must stay readable on them, so in light they are barely off white; a changed row's real signal is its `+` or `-` mark and a 3 px edge in `working` or `danger`. In dark they are deep green and deep wine.

**Change tints (`change-added`, `change-removed`):** the grounds of added and removed text in a diff shown Rendered (add-rendered-diff D13). No syntax colour is drawn on them, so they are strong enough to find a single word by. Blocks added or removed whole, and changed ones in Split, sit on the same tint at 45% over `surface`.

**Series (`series-1` to `series-8`):** the colours of chart marks, in a fixed order: blue, orange, aqua, yellow, magenta, green, violet, red. A chart takes them in that order and never cycles back, so a series keeps its colour as long as it keeps its place. They colour marks, legend swatches and read-out swatches only; text stays in text tokens. Inside a chart, yellow (`series-4`) and red (`series-8`) mean only "series 4" and "series 8"; everywhere else amber still means waiting on you or, on an agent's icon, an answer that is stuck, and danger still means an error.

**Code colours, a recorded exception:** syntax colours in code views come from GitHub's own themes, `github-light-default` in light and `github-dark-default` in dark (add-code-blocks D13), not from tokens. They reach the page only as classes in one stylesheet the app builds, never as markup or a `style` attribute. Every foreground they draw meets 4.5:1 on the code grounds, `surface`, `diff-added` and `diff-removed`, checked by `code_theme_meets_contrast`. Theme backgrounds are never drawn, and a rule whose text is unreadable without its own background draws plain.

**Contrast rules**, checked in both modes by `design_tokens_meet_contrast`:

- At least 4.5:1: `ink`, `muted`, `primary`, `danger` and `caution` on `bg`, `surface`, `stripe`, `stripe-hover` and `highlight`; each `on-*` colour on its role; `on-bar` and `bar-waiting` on `bar`; `ink` and `muted` on `diff-added` and `diff-removed`; `ink`, `muted` and `primary` on `change-added` and `change-removed`.
- At least 3:1: `control`, `working` and `waiting` on `bg`, `surface`, `stripe` and `stripe-hover`; `mark` on `bar`; every `series-*` on `surface`, where charts sit; on `bg`, `surface`, `stripe` and `stripe-hover`, `on-alert` in light and `alert` in dark, whichever sets the warning off in that mode. (Light `series-4` is a little under 3:1 on `bg`, so charts sit on `surface`, not `bg`.)

Adding a colour means adding its pairs to the test.

## Typography

One family: the system font (`system-ui, -apple-system, sans-serif`), tuned with weight and size rather than a bundled typeface.

- **Label Small (`label-sm`, 12/16, 600, uppercase, +0.05em):** column headings and section labels. The uppercase is a CSS `text-transform`, not part of the text.
- **Body Small (`body-sm`, 13/18):** meta lines, tooltips, toasts, card details, buttons.
- **Body Medium (`body-md`, 15/22):** the default for everything else.
- **Row Title (`row-title`, 15/22, 560):** page titles in a list row, a touch heavier than body so they lead the row.
- **Title Small (`title-sm`, 16/22, 650):** card and dialog headings, section headings.
- **Title Medium (`title-md`, 20/28, 700):** view headings such as Pages and Waiting on You.
- **Title Large (`title-lg`, 28/34, 750):** a page's own title in the page view.

Ages, counts and anything else that lines up in a column use `font-variant-numeric: tabular-nums`.

## Layout

A 4 px base grid: `xs` 4, `sm` 8, `md` 12, `lg` 16, `xl` 24, `2xl` 32. The layout holds in windows from 320 px wide up, at the browser's usual 16 px text size: the page never scrolls sideways. Widths given in rem are at that size too.

The main column is centred, with `xl` side padding outside its width, and widens in two steps with the window:

| Window | Column | Token |
|---|---|---|
| Narrower than 1,440 px (90 rem) | 64 rem | `content-max` |
| 1,440 px (90 rem) and wider | 80 rem | `content-max-wide` |
| 1,920 px (120 rem) and wider | 100 rem | `content-max-wider` |

Every box on a page spans the column, so their edges line up: question and option cards, notes, the plan's verdict, Answers and Messages, the message box, callouts, block inputs, banners, draft cards and decision asks, with their heading rows, controls and the boxes you type in. A draft's Edit Text sits on its title row, at the card's right edge.

**Draft cards** open as text: a Markdown draft rendered, any other exactly as written, with the spaces and line breaks it would be posted with (long lines wrap), both on a `stripe` ground. Edit Text puts the text box in its place, with focus at the start of the text; the button then reads Show Text, or Show Rendered on a Markdown draft, and takes focus back when pressed. Both show the text as it stands, your edit included; while that is your edit rather than the agent's text, sent or not, an outlined tag reading Edited sits right after the target tag, in the same style. An edit you haven't sent opens in the box, without taking focus, unless the form is read-only when the page opens. After that only the button, and the form becoming read-only, which shows the text, change which one is there: a new version never does, and never moves the focus or scroll of an open box, nor its caret while the words before it are the same (when they were rewritten, it goes to the end of the text). Nor does a page being rewritten: an open box stays where it is, disabled, until the form opens again. The character count and Reset to Agent Text stay under both. To a screen reader each button's name ends with its draft, as in "Edit Text of Release Notes". The agent's words take comments; your edit of them takes none, while the card's icons still work.

**Earlier Edits** is a tab on a draft card, there only while the draft has an edit of yours that a new version rewrote. A tab strip, Draft and Earlier Edits with its count, sits under the title row on a `line` rule, the chosen tab underlined in `primary`; the draft opens on Draft. The Draft tab holds the text or its box, the count, Reset to Agent Text and the verdict, so a verdict is never picked while the text is out of sight. The Earlier Edits tab lists each edit in a dashed box, newest first, closed to one line: the version it was last on, and the start of its text in `muted`. Open, it shows the whole text on the `stripe` ground, and Restore. A single edit starts open. Restore swaps the edit with what you have typed, goes back to the Draft tab and puts focus in the box, or on Edit Text when the box isn't open. The strip is one Tab stop: Left and Right move between the tabs, and Home and End go to the ends. When the last earlier edit goes while focus is in the list, focus moves to the draft's Edit Text or Show Text button.

Text inside those boxes keeps the laptop measure at every step: it is at most `text-max` (64 rem) wide, and never narrower than in a laptop window. The limit is on the text, not on the box around it. That covers the page header's title, lines and summary; the titles of cards and plan sections; option names, summaries, reasons, pros and cons and cost; a Markdown field's paragraphs, lists, blockquotes and headings, and the same in a report; answer and reply text; and a block input's label, help and hint. A box whose own text runs to its edge (a box you type in, a banner, plain draft text, an answer's text and quote) spans its box and takes end padding of whatever it has beyond `text-max`, so its text wraps there. The lines under Submit work the same way, so they stay under the buttons. Short controls (choice rows, tools, buttons) need no limit. A wide window shows space to the right of the text inside each box. Code or a table inside a list or blockquote stops with it; a report's folded `details` takes the report's width. Everything else uses the whole column: tables (Markdown, report, block and rows tables, result rows), code, Markdown rules, the page list, the card grid and the Work Status board. Code and diff views are not text for `text-max`: they take the whole width of their box. The page list's Clear Closed result keeps `text-max` whole. The page header's Message and Delete buttons sit at the column's right edge. Below 40 rem of window the header stacks: the title takes the whole row, so it wraps between words, and the buttons follow under it at the right, with `sm` space below them.

Some things keep their own width: report charts stop at `content-max`; Settings and the Not Paired screen stay `content-max` wide, centred; the finder, page previews, dialogs, toasts and the reply pill set their own.

The page list is a table laid out with CSS grid. In a window 48 rem or wider every row shares one column template, so each field starts at the same pixel on every row:

| Column | Width | Holds |
|---|---|---|
| Type | 1.5 rem | Page-type icon |
| Page | the rest (min 0) | Title link, one line, ellipsis |
| Repo | 9 rem | Repo label, muted, ellipsis |
| State | 5.75 rem | Waiting, Closed or Rewriting pill, or nothing |
| Agent | 1.75 rem | Agent mark: a dot or the unplugged icon |
| Age | 4.5 rem | Changed age, right-aligned, tabular |
| Open | 2 rem | Button that opens the page's session, or nothing |
| Pin | 2 rem | Pin toggle |
| Delete | 2 rem | Delete icon button |

Rows are 2.5 rem tall. Long titles and repos end in an ellipsis on screen but are whole in the accessible name.

Below 48 rem a row stacks, with every field kept, on the columns `1.5rem minmax(0, 1fr) 2rem 2rem 2rem`, 8 px apart, with 4 px between lines and `sm` padding above and below:

| Line | Holds |
|---|---|
| First | Type icon, title (up to two lines, then an ellipsis), age at the right |
| Second | State pill at the right, under the age, beside the title |
| Third | Agent mark, repo, then Open, Pin and Delete at the right |

The type icon, the title's first line and the age sit level at the row's top. Rewriting is wider than the two columns its pill sits in, so on such a row the title stops 1.25 rem sooner.

The page list can also be drawn as **Cards**, picked with the Layout switch. Each section's pages become a grid of tiles, `repeat(auto-fill, minmax(min(19rem, 100%), 1fr))` with an `lg` (16 px) gap, so a tile is never wider than the column: three across in the 64 rem column (each about 20.7 rem), four in the 80 rem column and five in the 100 rem column (each about 19.2 rem), two or one in a narrower window. Section headings and the held line stay as in the table. A tile, top to bottom:

| Part | Size | Holds |
|---|---|---|
| Preview | Full width, 12 rem tall | The page drawn at 40%, clipped, faded at the bottom |
| Title | Up to two lines | Title link in `row-title`, ellipsis after the second line |
| Undelivered | One `body-sm` line, always kept | "<n> answers not yet delivered" in `waiting`, only when there are any |
| Meta | One line | Repo (the rest, muted, ellipsis) and age (4.5 rem, tabular, right-aligned), 8 px apart |
| Footer | `1.5rem 5.75rem minmax(1.75rem, 1fr) auto`, 8 px gaps | Type icon, state pill, agent mark, then the buttons 4 px apart: Open (only when there is a session to open), Pin, Delete |

The undelivered line keeps its height when empty, so tiles in a row stay level. The footer's type and state cells are the table's widths. The agent cell takes the free space with its mark at the start, and the buttons end at the right edge, so each field sits in the same place on every tile, with or without Open. At 19 rem (17.5 rem inside its padding) all three buttons fit, the agent cell keeps about 2 rem and the repo keeps at least 12.5 rem. Below 23 rem of window, where a tile can be narrower than that, the footer tightens to `1.5rem 4.75rem minmax(1.75rem, 1fr) auto` with 4 px gaps, so the buttons still fit the 17 rem tile of a 320 px window. The Rewriting pill tightens there too, to `xs` side padding and no letter spacing, so it ends before the agent cell.

## Elevation & Depth

Blueprint is mostly flat: grounds, stripes and lines separate things. Two shadows exist, and only these:

- **Elevation 1:** `0 1px 2px rgb(13 22 38 / 8%)`, under cards that sit on the page.
- **Elevation 3:** `0 12px 32px rgb(13 22 38 / 24%)` (dark: `rgb(0 0 0 / 50%)`), under things that float above the page: dialogs, popovers, the page card.

They live in `theme.css` as `--ao-elevation-1` and `--ao-elevation-3`. A modal dialog also dims the page behind it with the `scrim`.

## Shapes

Soft but not round:

- **Small (`sm`, 4 px):** icon buttons, tooltips, skeleton blocks.
- **Medium (`md`, 6 px):** inputs, buttons, the list frame, banners.
- **Large (`lg`, 10 px):** cards, card grid tiles, dialogs, toasts, the page card.
- **Full (`full`, 999 px):** pills and dots.

Lines are 1 px; the waiting edge on a row is 3 px; the focus ring is 2 px with a 2 px offset.

## Motion & Micro-interaction

Motion confirms what the person did; it never draws attention to what an agent did. The card grid is the one exception: it follows an agent's changes under a still pointer, so it shows them as short moves rather than jumps. The table keeps the rule.

- **Fast (120 ms, ease-out):** hover changes and tooltips appearing.
- **Medium (180 ms, ease-out):** the page card and dialogs fading in.
- **Move (200 ms, `cubic-bezier(0.2, 0, 0, 1)`):** a tile or a section sliding to its new place in the card grid. It starts fast and lands softly.
- **Delays:** a tooltip shows after 150 ms of pointer rest (at once on keyboard focus); the page card after 500 ms of rest on a row or of focus on its title, and it waits 250 ms after the pointer leaves before closing; a comment's hover card after 300 ms of rest on its highlight (at once on its marker's focus), with the same 250 ms before closing; the finder's preview follows the highlight after 120 ms of rest, so holding an arrow key does not read every row.
- **Reduced motion:** under `prefers-reduced-motion: reduce` every transition and animation is off, skeleton shimmer and the card grid's moves included. Things appear, move and disappear at once.

**The card grid's moves:**

- A tile that changes place slides there over Move. A new tile fades in and grows from 96% over Fast. A removed tile fades out over Fast, kept at its last place, so its neighbours slide into the gap; it is inert from the start, so it takes no click and no focus.
- When the Waiting on You section appears or goes, it fades in or out over Fast and All Pages below it slides over Move, so it doesn't jump by the section's height.
- **Click guard:** a tile that just moved or arrived ignores pointer clicks for the length of the move plus 300 ms, so a click aimed at one page doesn't land on the page that slid under the pointer. A change of position arms it, never a hover effect; under reduced motion it still lasts 300 ms. Key presses are never ignored.
- No move scrolls the view or opens anything. It moves focus only to put back focus a change dropped: on the same control, else on the grid.

These values live in `theme.css` as `--ao-motion-fast`, `--ao-motion-medium` and `--ao-motion-move`.

## Voice & Content Strategy

Short, plain words, the way a colleague would say them. Title Case for headings, buttons and, in the menu bar menu, every short label of its own: items, states, badges and status lines. Sentence case for everything else, including a menu line that explains what happened or what to do. A page's title stays as its agent wrote it. In Title Case, write "Up To Date".

- Column headings: Page, Repo, State, Agent, Age.
- Pills: Waiting, Closed, Rewriting.
- Agent states, where the mark stands alone: "Agent working", "Running unattended", "Agent idle", "Agent idle, not listening", "Agent not listening, answer not delivered". Beside the mark: "Working", "Running Unattended", "Idle", "Idle, not listening", "Not listening, answer not delivered". "Answer" covers messages and comments too.
- Card lines: "2 answers not yet delivered" (one answer: "1 answer not yet delivered"), "Working · last hook 2 min ago" (the other states' words take the same place, as in "Idle, not listening · last hook 2 min ago"; no hook part before the session's first hook), "Running unattended", "This page was deleted", "Preview unavailable".
- Loading: "Loading pages" (read by screen readers; the skeleton shows it to everyone else).
- Layout switch: the group is "Layout", its buttons "List" and "Cards". The card grid's tiles use the row's words and the card line for undelivered answers.
- Block pages: an optional input says "Optional" after its label; callouts lead with their tone's word, Note, Warning or Risk.
- Name a control by what it does to what: "Delete Pick A Database", "Pin Pick A Database", "Dismiss <toast title>". The open button puts a colon after its label: "Open in Claude: Pick A Database".
- No exclamation marks, no jokes in errors, no blame. Say what happened and what the person can do.

## Components

Each colour-bearing component in the front matter has a `-dark` twin with the same shape and the dark colours, so the linter checks both modes.

### Top Bar and Navigation

The top bar is `bar` with `on-bar` text in both modes. It holds the app mark, then All Pages, Waiting on You and Settings, each an icon beside a visible word (18 px icons). The active link has a 2 px `mark` underline. Waiting on You shows its count in `bar-waiting`. Focus rings inside the bar use `mark`, not `primary`. While the live connection is down, "Reconnecting…" shows at the bar's right end.

The bar stays one line high and gives way in steps as the window narrows, the rare status first:

| Window | What Changes |
|---|---|
| Below 49 rem | The status shows as the `reconnecting` icon, in `on-bar` (amber is for work that needs the person). It takes keyboard focus for its tooltip; at 49 rem and wider the words take none |
| Below 45 rem | Each nav link shows its icon only, with its label as a tooltip; a link that shows its label has no tooltip |
| Below 29 rem | The brand shows its mark only (a logo, not an icon, so it has no tooltip; All Pages beside it opens the same view), and the bar's side padding and gap drop from `xl` to `md` |

The Waiting count never gives way. Hidden words stay for assistive technology, so every link keeps its name and the status is still announced.

The bar stays at the top of the window as the page scrolls, above everything on the page, comment cards and page previews included; only a modal dialog covers it. Nothing is left behind it: whatever is placed, measured or scrolled to against the top of the window starts from `topInset()` in `web/src/top/inset.ts` (`--ao-top-inset` in CSS), never from 0. Its words can't be selected: a selection dragged up onto it would jump to the start of the page.

**Update bar.** In a tab whose web app has been replaced, a bar is attached under the top bar: `surface`, a 1 px `line` bottom edge, "Agent Office was updated." in bold, "Reload to use the new version.", and a primary Reload button at the right. Once anything was typed, or picked in the form, on the screen, and while anything sent isn't stored yet, it adds "Text you typed and haven't sent may be lost." in `muted`, which also describes the button. It stays until the tab reloads, takes no focus, and has nothing to dismiss it. At the top of a page it pushes the page down; on a scrolled page, or while you type in one, what you are reading stays where it is. Below about 24 rem the button wraps under the words. In a window less than 25 rem high, such as one zoomed to 400%, it is compact: it leaves out "Reload to use the new version.", its text is 12 px, its padding is tighter, and the button stays beside the words.

### Buttons

- **Primary:** `primary` fill, `on-primary` text, `md` radius. One per view, for the action the view is for.
- **Secondary:** `surface` fill, `ink` text, a 1 px `control` edge.
- **Danger:** `danger` fill, `on-danger` text. Only the confirming button of a destructive step (Delete, Stop), never the button that opens the step.
- **Text:** no edge or fill, `primary` text like a link, underlined under the pointer, at least 24 px tall. For a small step beside a control, such as Clear on a block input or Open in Claude on the made-by line.
- **Icon button:** 32 px square, `sm` radius, `control` edge, a 16 px icon, an accessible name and a tooltip.
- **Unavailable:** a button that must keep focus when it stops working (Change Answer) is marked `aria-disabled="true"`, never `disabled`, with an `aria-describedby` reason, and ignores clicks. It looks like a disabled button: 50% opacity, a plain cursor and no hover fill.

Every focusable control shows a 2 px `primary` focus ring with a 2 px offset (`mark` inside the top bar).

### Inputs

`surface` fill, `ink` text, a 1 px `control` edge, `md` radius. The focus ring replaces the edge colour, never only a colour change.

A toolbar select draws its own caret: a 16 px `muted` `ChevronDown`, 10 px in from the end edge, centred on the control's height, the mirror of the icon at its start. The browser's own arrow is hidden.

### Block Controls

A blocks page draws its blocks in order, each input from the existing `input`, button and card styles. The agent sends content and choices, never looks: no colours, sizes or styles.

Every input has a visible label in `row-title`, its `help` under it in `muted` `body-sm`, then the control, then one message line. States:

- **Required** is the default and is not marked on screen; the control carries `aria-required="true"`. An optional input says "Optional" after its label in `muted`.
- **Invalid:** a value out of bounds, or a required input still unanswered when Submit is pressed. The control carries `aria-invalid="true"`, and the message line shows a 16 px `CircleAlert` and the problem in `danger` `body-sm`, tied to the control by `aria-describedby`. The edge turns `danger` on text, number and date boxes, text areas, option cards and the toggle's switch track. In `rows` only the rows at fault (no pick on a required input, a note waiting for its pick, a pick refused) turn: their choices and note box take the edge, and only their radio groups carry `aria-invalid` and the message. The slider has no edge of its own, so its message carries it. The colour is never the only sign: the message says what is wrong. It clears as soon as the value is fixed.
- **Clear:** an optional `choice` or `toggle` holding a value shows a Clear text button after its label, and an optional `rows` input one after each row holding a pick or a note. It takes the value (and Other text, or the row's pick and note) away, so the input is blank again, and moves focus to the control. Not shown in a preview or on a form you can't change.
- **Preview:** the same controls, disabled and inert, as card previews are.

The controls, by block type:

- **`choice`:** the options page's option cards, one pick, with Recommended marks as there. With `other`, a last card holds a text field.
- **`multi`:** the same cards, each with a checkbox. When `min` or `max` limits the picks, a `muted` line under the label says how many. The group can't carry `aria-required` and no single checkbox is required, so a required `multi` says so in its description instead, in visually hidden text after that line.
- **`field`:** an `input`; `multiline` makes it a text area four lines tall with a resize handle. It doesn't grow on its own.
- **`number`:** a box 10 rem wide with tabular figures and its `unit` after it in `muted`. As a slider, the browser's own range control tinted `primary` (`accent-color`), which fills the part up to the thumb without a per-value style; the value and unit sit beside it in `ink`, `min` and `max` at the ends in `muted` `body-sm`.
- **`date`:** the browser's date box in `input` style, 12 rem wide.
- **`toggle`:** a checkbox drawn as a switch, a 36 × 20 px `full` track. Off: `surface` with a `control` edge and knob. On: `primary` with an `on-primary` knob. A toggle with no default starts unset, required or not: the checkbox's `indeterminate` property (read out as mixed; never `aria-checked` on the input, no `switch` role, no `required` attribute, which would refuse No), drawn as a `stripe` track with a `control` edge and the knob centred. The word beside it, Yes, No or Not set, says which; it is hidden from assistive technology, which reads the state.
- **`rows`:** a table with the list's stripes and dividers; each row ends in its `choices` as a group of radio buttons drawn as the existing choice pills (a `line` edge, the picked one ringed in `primary`, as a draft's verdicts are) and, with `note`, a text field under the row. Below 40 rem of width a row stacks: its cells, then its choices.
- **A folded `group`:** a disclosure button with the title in `title-sm` and a 16 px `ChevronRight` that turns down when open, `aria-expanded` set. Folded with unanswered required inputs inside, its header says how many in `muted`, and that count describes the button.

### Callouts

A callout is agent text the page sets apart by tone: `info`, `warning` or `risk`.

| Tone | Colour | Icon | Word |
|---|---|---|---|
| `info` | `primary` | `Info` | Note |
| `warning` | `caution` | `TriangleAlert` | Warning |
| `risk` | `danger` | `OctagonAlert` | Risk |

It sits inside the page body, in reading order with the other blocks: `surface`, a 1 px edge all round in the tone colour, `sm` radius, no shadow. The first line holds the 16 px icon and the word in `label-sm`, both in the tone colour; the body follows in `ink`. It has no dismiss button, is no live region and never moves. Banners and toasts are the app's own voice, and a callout must never pass for one. What sets it apart is its tone-coloured edge and its icon-and-word first line; it never takes a banner's `control` edge or `md` radius, or a toast's corner, shadow or dismiss button.

### Made-By Line

The line under a page's title, in `muted`: "By <session label> · <agent mark and words> · changed <age>". When the page's session can be opened, a text button ends the line: the `open` icon and the label the service gives, today "Open in Claude". It adds no height to the line. Without a session to open, the line ends at the age. The line says when the session isn't listening on any page, closed or not.

A press that fails shows "Not opened (<code>)" beside the button in `danger`, as an alert, until the next press. Success shows nothing, since the app comes forward. The button is never disabled while it works, so it keeps focus; a second press meanwhile does nothing. When the page passes to a session that can't be opened, the button goes, but one that has focus stays, unavailable, until focus leaves it. The open buttons in rows and cards do the same.

### Layout Switch

A group named "Layout" holding two icon buttons, "List" (`List`) and "Cards" (`LayoutGrid`), each with `aria-pressed`, a 16 px icon and a tooltip repeating its name. It sits at the right end of the All Pages toolbar and at the right end of a slim toolbar of its own at the top of Waiting on You. Pressing the pressed button does nothing.

The choice is kept in this browser and shared by both views. A first visit, or a stored value it doesn't know, reads as List. If the browser won't store it, the choice lasts until the tab closes. Another open tab picks a change up on its next load, never live. Switching keeps the search, filter and sort, leaves focus on the pressed button and doesn't scroll.

### List Table and Rows

The list is an ARIA table (`table`, `rowgroup`, `row`, `columnheader`, `cell`) on the grid described under Layout.

- **Heading row:** `label-sm` in `muted`. Type and Actions headings are visually hidden, and Actions spans Open, Pin and Delete; Agent shows its word over an icon column; Age is right-aligned. Headings do not sort (sorting stays in the toolbar). Below 48 rem the row is visually hidden and still names the columns, and the first row takes the table's rounded top corners.
- **Rows:** one line high, or stacked below 48 rem, in the same reading and Tab order. `surface`, with every second row `stripe` and the row under the pointer `stripe-hover`. Dividers are `line`. A waiting row has a 3 px `waiting` bar on its left edge.
- **Type cell:** the page-type icon as an image named "<Type> page".
- **Title cell:** the title link in `row-title`.
- **Repo and Age:** `muted`; age is tabular and right-aligned.
- **Agent cell:** the agent's mark, named by its state (see Voice & Content Strategy). The words live in the name and the tooltip, not on screen. The mark is a dot, or the unplugged icon once an idle session has had nothing listening for 10 seconds, with the warning on it while the page holds an answer not yet delivered. A closed page with nothing undelivered keeps the idle dot, named "Agent idle": it asks nothing, and marking every old page would bury the few that matter. The row's height and columns are the same with each mark.
- **Open:** an icon button named "<label>: <title>", with the label as its tooltip, that opens the page's session. With no session to open the cell is empty and holds nothing to focus, so Pin and Delete stay put. A failure shows in the row's problem line, which it shares with Pin. In a stacked row that line sits under the title, which keeps its width, and wraps.
- **Pin:** one toggle button, `aria-pressed`, always named "Pin <title>". Pressed, its icon fills with `primary`. There is no separate Pinned badge and no Unpin name.
- **Delete:** an icon button named "Delete <title>" that opens a confirm dialog.

The finder's rows use the same type icon, pill and age columns, without the actions.

### Card Grid and Tiles

The Cards layout of the page list, on the grid described under Layout. Each section's tiles are a list (`role="list"`), one item per tile.

- **Look:** `surface`, `lg` radius, a 1 px `line` edge, Elevation 1, `md` padding around the lines under the preview. A waiting tile has the 3 px `waiting` left edge. The pointer over a tile turns its edge `control`. A tile whose page is gone greys out as a gone row does.
- **Preview:** the same live preview as the page card, drawn at 40% (a 48 rem canvas shown 19.2 rem wide) on `stripe`, clipped to the tile's width and 12 rem, with the card's bottom fade. It is inert and hidden from assistive technology. Only tiles on screen or within one screen of it draw their preview; the others show the preview skeleton until they come near. Every tile's data stays live either way.
- **Title:** the title link, whole in its accessible name. Its click area stretches over the preview and the title, so a click on either opens the page. The lines below sit above that area and keep their own controls.
- **Fields:** type icon, pill, agent mark, repo, age, Open, Pin and Delete are the row's, with the same names, tooltips and behaviour. Delete opens the same confirm. The agent mark's tooltip names its state, and a closed tile leaves out not listening as a closed row does.
- **Keyboard:** Tab goes title, Open (where there is one), Pin, Delete in each tile, tile after tile in reading order. There is no arrow-key navigation.
- **No page card.** Resting on, focusing or clicking a tile opens no popover; the tile already shows what a glance needs.
- **Holding still:** the grid applies changes as they arrive, under a still pointer too, and shows them with the moves under Motion. It holds still only while keyboard focus is inside it or a confirm opened from it is up; focus from a mouse click doesn't hold it. While held it behaves as the table does: changes wait, counted beside Show Now.
- **Loading:** six skeleton tiles (preview, title, meta and footer blocks) with the visually hidden "Loading pages" status.

The table keeps its own rules: it holds still under the pointer or any focus, and nothing in it moves.

### Pills and Badges

`full` radius, `label-sm`.

- **Waiting:** `waiting` fill, `on-waiting` text.
- **Closed:** outlined in `control` with `muted` text and no fill of its own, so it sits on the row's ground.
- **Rewriting:** outlined in `primary` with `primary` text and no fill, as the Agent tag is: something is under way, and nothing is asked of you. A page that is also closed shows Closed.
- **Status badges** on check pages: success in `working`/`on-working`, failure in `danger`/`on-danger`, held or closed in `waiting`/`on-waiting`.
- **Submitted:** the success badge's `working`/`on-working`, the same shape as Recommended, right after the option, choice or verdict your answer picked. It stays while you change your answer, so you can see what you are changing from.
- **Read Only:** a plain tag, `line` edge and `muted` text with no fill, at the start of the read-only form's line.

### Read-Only Answer Form

After Submit the form keeps your answer. While the agent works on it, the form is read-only: its choices and text boxes are disabled at 60% opacity, Submit is off, and Change Answer sits beside it. Under the buttons, a full-width `muted` line starts with the Read Only tag and says when you submitted and whether the agent has taken it yet. The line is a polite live region, so the change from waiting to taken is announced without moving focus.

Change Answer shows on every open question page that has your answer on any version, and is unavailable (see Buttons) unless the form is read-only. Pressing it unlocks the form and moves focus to the first choice or text box in sight, never to a button that shows content, such as a mock-up or Copy; with every question folded away, to the first group's toggle. While your work still equals what you sent, Submit stays off with "Nothing changed since you submitted" in `muted` beside it. On a closed page your answer shows greyed, its text boxes at the same 60%, with its Submitted tags, with no Read Only tag and no Change Answer.

### Page Being Rewritten

While the agent rewrites a page, the header has the Rewriting tag and a banner sits above the form: "The agent is rewriting this page." in semibold, then "You can't submit this version. The new one shows here when it's ready, and you can still comment or send a message.", and the agent's reason under it in `muted`. The reason shows there only, not in the header too. The banner is a polite status. The old version stays in view, its choices and text boxes disabled at 60% opacity and Submit off, described by the banner; comments and the message box work. Change Answer, where it shows, is unavailable, with "Not available while the agent rewrites this page". A report has the tag and the banner, without "You can't submit this version."

A Submit the lock catches on its way says "Your answer wasn't saved, because the agent was rewriting this page. Your choices are kept.", until the new version shows, you submit again in any tab, or the page closes; if the page closed first, it says only that the answer wasn't saved. Lines that ask you to submit are hidden during the lock, as is what the last Submit found missing: the line by Submit, and on a block page the message and red edge on each input. They come back if the rewrite is dropped, moving nothing into view. What the service refused stays.

### Page Changed Type

When a page you have open becomes another type, a banner at the top, under the page's header, says "The agent changed this page from Options to Plan.", with Got It, a plain button, at its right edge (under the text where the two don't fit on one line). After several changes it names the latest. The text is a polite status.

- **Submit:** off until you press Got It or change something on the form, with "The page changed type: press Got It above, or change something, to submit" in `muted` beside it, so a click meant for the old page sends nothing. What the app puts on the form, such as picks from your last answer, doesn't count, nor does Pick This in the full-size mock-up view, which hides the line. Messages and comments aren't held.
- **Going away:** either one takes the line away. Got It moves focus to the form's first control, as Change Answer does, or to the page's heading where there is no form. Until then nothing moves focus or scrolls.
- **Only where you saw it change:** a page you open or reload after the change has no line.

### What You Had Typed

When a page becomes another type, the picks you hadn't sent go, and the text you had typed is listed in a card above the page, reports included. It is open from the start, so you see at once that nothing was lost.

- **Card:** a page card headed "What You Had Typed", with Dismiss, a plain button, at its right, then one line in `muted`: the page changed type, none of this is on the new page, and a click on a text copies it. It doesn't say the text wasn't sent: some of it may have been.
- **Each text:** what it was for in 600 weight ("Note on Ship It"), its version in `muted`, then the text as typed, line breaks and spaces included, on `stripe` with `md` radius, stopping at `text-max`. Newest version first.
- **Copying:** a click anywhere on a text copies all of it. It takes `stripe-hover` and a pointer cursor under the pointer, and shows the tooltip "Click to copy" at the start of the text, or at the icon when that is under the pointer or has focus. At its right is a Copy icon button, always in view, which does the same from the keyboard and by touch. After a copy the icon is a check for 2 seconds, the tooltip reads "Copied" ("Copy failed" if the copy failed), and a polite status says the same. Dragging across part of a text selects it and copies nothing.
- **Going away:** all of it goes when an answer sent with it listed is saved, with Dismiss, which moves focus to the page's heading, and when the page is closed. Another tab that is open lists it until reloaded.
- Nothing in it can be commented on: it is yours, not the page's.

### Why It Is Recommended

A recommended option's card gives the agent's reason under the `field-label` "Why I Recommend This", as body text like the summary: after the summary, before pros, cons and cost. It has no colour, edge or box of its own, since the Recommended tag already marks the card. A page from before reasons were required shows the tag alone. The tag describes the card's radio or checkbox, so a screen reader says it with the option, and in a narrow window it goes under a name it doesn't fit beside.

### Decision Cards

- **Yes or no:** the fields Change, "Why I Recommend Approving", "If You Reject" and Risk, each under a `field-label`, then Approve and Reject as inline choices. The Recommended tag sits inside Approve's box, after its name, so it can't be read as Reject's, and is part of the button's accessible name.
- **Choice:** The Choice and Risk, then each named choice as an option card, stacked, with what happens in the summary's place, the tag beside the pick's name and its reason under "Why I Recommend This".
- **Drafts:** the tag sits inside Approve or Skip in the same way, and the reason is under "Why I Recommend Approving" or "Why I Recommend Skipping".
- **Without a pick:** plain choices, and asks from before this rule, have no tag, and their reason is under "Reason".

### Pros and Cons

Option cards list pros and cons without bullets. Each pro starts with a bold plus in `working` and each con with a bold minus (U+2212) in `danger`, in a fixed 1 ch column so the text lines up. The marks are drawn in CSS with empty alternative text: the Pros and Cons labels already tell a screen reader which list it is.

### Mock-Ups

An option or a decisions page's ask can carry a mock-up: an agent's picture in up to four frames, such as Before and After. A block page can also show one on its own, in an image block. The picture brings its own colours; everything around it uses the tokens.

- **Thumbnail:** the frame the agent marked as the cover, or else the first, between the card's heading line and its summary, in a box 20 rem wide (or the card's width, if narrower) and 12 rem tall, on `bg` with a `line` edge and `md` radius. The image keeps its shape, centred, and is never drawn above its own size. The box is that size while the image loads, so its arrival moves nothing. Cards stay stacked.
- **Frame count:** with several frames, "3 frames" in a `surface` pill over the box's bottom right corner. It describes the thumbnail's button and isn't part of its name. When the agent marked a cover, the pill names the frame shown and its place instead, "After, 2 of 2", so the full-size view opening on another one is no surprise. It stays on one line inside the box: a long label is cut short with an ellipsis, the place never is. A cover on an only frame shows no pill.
- **Enlarge:** the whole thumbnail is one button, named "Enlarge mock-up of <name>" and described by the image's `alt`. The pointer turns to a magnifier and the edge to `control`. It opens the full-size view and never picks the option or decides the ask; the rest of an option's card still picks. It works on a closed or read-only page.
- **Image block:** the picture across the column, in the thumbnail's box made as wide as the column. It is never drawn above its own size, a smaller one is centred, and its shape sets the height, at least 12 rem. It is the same enlarge button, named by the caption or, without one, by the first frame's `alt`. The caption sits under it in `muted`, 13 px, then a button per frame when there are several, as in the full-size view, in place of the frame count. A frame on its way keeps the last one's height, so the buttons don't move from under the pointer.
- **Full-size view:** a modal dialog over the scrim, as tall as the window and up to `content-max-wider` wide, less 1 rem each side. It keeps that size whatever it shows, so stepping moves no control from under the pointer. Top to bottom: the item's name in `title-md` with its place ("2 of 3") in `muted`; the image on `bg`, as large as fits but never above its own size; its `alt` as a caption, which names it; a button per frame when there are several, the one shown pressed (a `primary` ring); then Previous, Pick This, Next and, at the right, Close. It shows each item's first frame when it opens on it or steps to it, whichever frame the card shows, so Before comes before After.
- **Moving in it:** Previous and Next, or the Left and Right keys, step through the options or asks that have mock-ups, without wrapping; at an end the button is unavailable but keeps focus. Keys 1 to 4 pick a frame. A polite live region names each one stepped to. An image block has nothing to step to, so it shows no place, Previous or Next. Escape, Close or a click on the backdrop closes it, since there is nothing to confirm, and focus goes to the thumbnail of the item shown last.
- **Pick This:** picks the option shown, as clicking its card would, and the view stays open. Pressed, it fills with `primary`; its words never change. It isn't there when the option can't be picked, nor for an ask, whose choices are its own, or an image block.
- **Agent changes:** the view never closes, steps or moves focus on its own. A changed image is redrawn in place. When the mock-up goes, the view says "This mock-up was removed in a new version." and offers only Close. A control that goes while it has focus stays, unavailable, until focus leaves it.
- **Can't be drawn:** in the image's place, in `muted`: "Mock-up no longer kept" over its `alt`, with the thumbnail disabled; or "Mock-up didn't load" with Try Again.
- **Preview:** page cards, tiles and the finder draw the `Image` icon (20 px) over "Mock-up" in `muted`, in a box the thumbnail's size, or as wide as the column for an image block, whose caption still shows. They never load the picture.

### Icons

Icons come from Lucide, drawn as SVG elements from its icon nodes (`stroke="currentColor"`, 2 px stroke, round caps and joins), never from an HTML string. One map in `web/src/icons/map.ts` names every icon the UI uses. Sizes: 16 px in rows, the toolbar and buttons; 18 px in the top bar; 20 px in page headers; 12 px for the warning on an agent's icon.

- **Page types:** options `ListChecks`, decisions `SquareCheckBig`, plan `ListOrdered`, draft `PenLine`, checks `CircleCheck`, work `Table2`, report `FileText`, blocks `Blocks`.
- **Block pages:** callouts `Info`, `TriangleAlert`, `OctagonAlert`; invalid `CircleAlert`; folded group `ChevronRight`.
- **Navigation:** All Pages `Layers`, Waiting on You `Inbox`, Settings `SlidersHorizontal`, the live connection down `Unplug` (`reconnecting`), find `Search`, filter `Funnel`, sort `ArrowUpDown`, select caret `ChevronDown`, back `ArrowLeft`.
- **Layout:** List `List`, Cards `LayoutGrid`.
- **Actions:** pin `Pin`, unpin `PinOff`, delete `Trash2`, message `MessageSquare`, open a page's session `SquareArrowOutUpRight` (`open`, used for nothing else), Clear Closed Pages `BrushCleaning`, dismiss `X`, stop `CircleStop`, copy what you had typed `Copy` (`copy`), and just copied `Check` (`copied`).
- **States:** waiting `Bell`, closed `Archive`, unattended run `Moon`, stale `Clock`, an idle session not listening `Unplug` (`not-listening`), an answer stuck because of that `TriangleAlert` (`undelivered`). `not-listening` shares its picture with `reconnecting` on purpose: each has its own place and words.
- **Comments:** Comment `MessageSquarePlus` (`comment`), on an item and in the Comment control, a focused idle comment marker `MessageSquare` (`comment-idle`), a comment awaiting the agent `Clock3` (`awaiting-reply`).
- **Mock-ups:** a mock-up in a preview `Image` (`mockup`).

The working, unattended and idle agent marks are not icons but 8 px dots: a filled `working` dot with a soft ring, a filled `primary` dot, and a hollow `control` ring. Not listening is an icon: 16 px, in `ink`, centred where the dot was in rows and cards. Its warning is a 12 px triangle filled `alert` and drawn in `on-alert`, over the icon's bottom right corner and 4 px past its right and bottom edges. The warning takes no room, so the icon sits at the same point with and without it.

An icon beside a word is hidden from assistive technology. An icon alone gets its meaning from the name of its control or cell, and shows a tooltip.

### Tooltips

A small inverted label: `ink` fill with `surface` text, `body-sm`, `sm` radius. It shows after 150 ms of pointer rest, or at once when its control gets keyboard focus. The rest starts only when the pointer really moves over the control, so a control sliding under a still pointer (a moving tile) opens no tooltip. It hides when the pointer leaves (but stays while the pointer is on the tooltip itself), on blur, and on Escape. A tooltip repeats the accessible name, or, on the comment icons, its verb; it never holds the only copy of anything.

It hangs centred under its control, except where that would run past the window: the Reconnecting icon's ends at the icon's right edge, a kept text's Copy icon's likewise, a kept text's own starts at the text's left edge, and below 48 rem the type and agent tooltips, in rows and on cards, start at their cell's left edge. There a card's agent tooltip also wraps at 160 px, padding included, since the longest name would run past the window; the shorter names stay on one line.

### Page Card and Preview

The page card gives the detail of one page without opening it.

- **Content:** type icon and name, title, state (Waiting, Closed, Rewriting or Open), owner, agent state and last activity ("Working · last hook 2 min ago", or "Running unattended"; not listening shows here for any page, closed or not), changed age, undelivered answers, whether it is pinned, and a live preview.
- **Look:** `surface`, `lg` radius, Elevation 3, about 26 rem wide.
- **Placement:** to the right of the row's title cell when there is room, else below; never over the row it describes. It is a popover (`role="dialog"`, named "<title>: details") in the top layer.
- **Opens:** after 500 ms of pointer rest on a row (not on its Open, Pin or Delete), after 500 ms of keyboard focus on the title link, or at once, pinned open, on a click on the type, state or agent cell.
- **Closes:** pointer away from row and card for 250 ms (unless pinned), focus leaving both, Escape (focus goes back to the title link), a click outside, the list scrolling, or a pinned card's close button. One card at a time.
- **Live:** its text follows live changes without moving focus or position. If the page is deleted, the card says "This page was deleted" and closes when the pointer or focus leaves.

The **preview** draws the page with the same components as the page view, at half size, in a frame clipped to 24 × 15 rem with a fade at the bottom. The frame is inert and hidden from assistive technology; the card's text carries the meaning. Reports in a preview are drawn by a body-only component that sanitises the same way as the page view and touches nothing outside its own shadow root. While loading, the frame shows the preview skeleton; if the read fails it says "Preview unavailable".

### Charts

A report's Markdown can hold line, bar and scatter charts. A chart is drawn as SVG on `surface`, as wide as the report column up to `content-max` (64 rem) and 240 px tall, with `label-sm` text in `muted`.

- **Marks:** lines are 2 px with round joins. Scatter points are 8 px across with a 2 px `surface` ring. Bars are grouped by category with a 2 px gap, rounded 4 px at the top, standing on a zero baseline (the axis bottom when zero is out of range). Gridlines are `line`, 1 px, on the y ticks; the axis baseline is `control`. There is one y axis per chart, always.
- **Colour:** series take `series-1` to `series-8` in order, never cycled. Colour is never the only way to tell series apart.
- **Legend:** with two or more series, a list above the plot with a swatch and the name in ink.
- **End labels:** a line chart with one to four series also names each line at its last point, pushed apart so labels never overlap. Longer names end in an ellipsis; the legend has them whole.
- **Hover:** over a line or bar chart the pointer snaps to the nearest x (or category), draws a thin `control` guide, and shows a small box with the x value and each series' swatch, name and value. In a scatter chart the nearest point is ringed and the box names its series, x and y. The box appears only on a real pointer move and goes when the pointer leaves. It is not read aloud; the table is.
- **Show Table:** a button under the plot opens a table of every point, one row per x and one column per series, in a box about 20 rem tall that scrolls. It reads "Hide Table" while open. Previews have neither hover nor the button.
- **Waiting:** a chart with no data yet shows "Waiting for data" in a box the height of a plot, so data arriving moves nothing below it, except the legend row that appears with two or more series.
- **Can't be drawn:** a chart that breaks a rule shows "This chart can't be drawn:" and the reason, in the same box.
- **Notes:** one line under the plot, always there and empty when there is nothing to say. It says when scatter series beyond the third aren't drawn, and how many points at or below zero a log axis left out.
- **Motion:** none. A chart that gets new data redraws at once.
- **Comments:** chart text is not report text. A chart can't be commented on, and drawing or opening one never moves a comment's highlight.

### Code

Code in any Markdown field, and code blocks, draw as a code view: a box on `surface` with a 1 px `line` edge and an `md` radius, in the system monospace font at 13/20.

- **Rows:** one per line, never wrapped; a long line scrolls the box sideways. The code box takes focus, named "Code" (or its title), so the keyboard can scroll it, and shows the `primary` focus ring inside its edge.
- **Line numbers:** on code blocks only, in `muted`, right-aligned in a gutter. They are CSS, not text, so they can't be selected, copied or commented on. Fences in Markdown have none.
- **Colours:** from GitHub's themes (Colors), switching with the mode. Code draws plain at once and takes its colours when the highlighter is ready; only the colours change, so nothing moves.
- **Not code:** the title, Copy and Show All can't be selected, so a selection across a view copies only its code.
- **Bar:** above the code, a code block's title in `muted` monospace, then Copy, a text button. After a copy it reads "Copied" for 2 seconds ("Copy failed" if the copy failed), and a polite status says the same.
- **Show All:** past 20 lines the rest folds behind a text button under the code, "Show all N lines", which becomes "Show first 20 lines". Folded lines stay in the page, so find in page reaches them and opens the view.
- **Previews:** drawn still: folded, with no control in the tab order.

### Diffs

A `diff` or `patch` fence, or a diff block, draws as a diff view: the code view's box, with the patch shown file by file.

- **File header:** on `stripe`, the collapse toggle with the file's path (old → new for a rename) in `ink` monospace, its counts ("+12 -3") in `muted`, then Rendered (Markdown files only), Split and Copy, text buttons. Copy writes that file's part of the patch exactly, headers included. The header can't be selected.
- **Rows:** each hunk's `@@` line on `stripe` in `muted`, then one row per patch line, never wrapped, starting with its own `+`, `-` or space in `ink`. That mark is the row's text, so added and removed lines are told apart without colour. Added rows sit on `diff-added` with a 3 px `working` edge on the left, removed rows on `diff-removed` with a 3 px `danger` edge. Old and new line numbers are CSS, in `muted` gutters. Code takes its colours from its file's extension, as in a code view.
- **Unchanged lines:** where hunks skip lines, and above a first hunk that starts after line 1, a `muted` italic marker on `stripe` says "18 unchanged lines" ("1 unchanged line"). The lines aren't in the patch, so it can't open.
- **Split:** a pressed Split (`aria-pressed`, a `primary` edge) draws the file side by side: old on the left, new on the right, each half the box, with each run's removed and added lines paired in order and context on both sides. Rows keep one line height, so pairs stay level. Only the layout changes, never the text's order.
- **Rendered:** on a Markdown file, a pressed Rendered (`aria-pressed`, the same edge as Split) draws its hunks as one formatted document in place of the rows, with the unchanged-lines markers between them.
  - **Words:** added words are underlined on `change-added`; removed words are struck through on `change-removed`. The author's own strikethrough is a dotted line with no tint. The block they are in has a 3 px `control` edge.
  - **Blocks:** a block, list item or table row added or removed whole sits on the tint at 45%. Blocks and items also have a 3 px `working` or `danger` edge and a `+` or `−` in the margin; a row's words are underlined or struck through.
  - **Code:** a changed code block marks its lines with a tint, an edge and `+` or `−`, without syntax colours.
  - **Split:** the old document on the left and the new one on the right, with matching blocks level and a `line` rule between them. A changed block has the tint and edge of its side.
  - **Notes:** "New file" or "Deleted file", then the document without marks; or "No visible changes when rendered", "Only list numbers or table alignment changed" (neither is marked) or "This file can’t be shown rendered".
  - The document doesn't fold; a long code block in it does.
  - A table wider than its column scrolls sideways, and takes focus while it does, with the `primary` focus ring.
- **Folded lines:** past 20 lines of code a file folds behind Show All, as a code view does. A fold inside a run of removed and added lines falls at the same pair on both sides, and a `muted` italic marker says "N more removed lines" where the removed side folds.
- **Collapsed files:** in a diff of more than five files, files six onward start collapsed to their headers; every file's toggle (`aria-expanded`) opens and closes it.
- **Not a patch:** text that doesn't parse as a patch draws as a code view coloured as `diff`.

### Finder

The Command-K finder is a dialog `min(64rem, 100vw - 2rem)` wide with two panes: results, which take the width left over, and beside them a 26 rem pane (the card's width) labelled "Preview", holding the highlighted page's card content without the popover behaviour. The preview follows the highlight after 120 ms of rest. Below 52 rem of viewport width the pane is hidden.

### Dialogs

Confirm steps (page Delete, row Delete, Clear Closed Pages, Stop) are modal dialogs: `surface`, `lg` radius, Elevation 3, `xl` padding, over a `scrim` backdrop with the rest of the page inert. Focus starts on Cancel, the safe action; Tab stays inside; Escape and Cancel close it; focus goes back to the control that opened it (after a successful row delete, to the list view's heading). A click on the backdrop does nothing: a confirm needs a button. A dialog opens only from the person's own click or key press.

### Toasts

Bottom right, stacked with the newest above. `surface`, `lg` radius, Elevation 3, `body-sm`, with a type icon and a dismiss icon button named "Dismiss <title>". A toast never takes focus.

### Threads

A message the agent replied to becomes a thread in Answers and Messages: one group, named "Thread: " and the quote below, that keeps the first entry's row as it was. The agent's replies and your reply-backs follow it in time order, indented under it beside a 2 px `control` rule on the left (`sm` in to the rule, `md` from the rule to the text). A Reply button (Secondary) ends the thread, in line with the entries, named "Reply: " and the quote for screen readers. A comment's thread is not one of these: it lives in its card, behind its highlight or its item's marker, and in the Comments index (see Comments), and the reply pill's Show opens it there.

- **Agent reply mark:** an outlined tag reading Agent, `primary` edge and text with no fill, then the time in `muted`. The reply's text is drawn as the same Markdown as summaries. It has no status badge: a reply is never held or delivered. Your reply-backs keep the message row's look, status badge included, so the two read apart at a glance.
- **Message box hint:** beside the counter, in `muted` `body-sm`: "Enter to send, Shift or Cmd with Enter for a new line". It describes the text box, after the chip when one is set, and wraps under the counter on a narrow window.
- **Replying To chip:** one line above the message box, `surface` with a 1 px `line` edge, a 3 px `primary` left edge and `md` radius, in `body-sm`. "Replying To" in `muted` semibold, then the quote in `ink`: the first 80 characters of the thread's first entry, cut with "…" and ellipsed to the line. A Clear text button ends it. The chip describes the text box, and while it is set the send button reads Send Reply.
- **Reply pill:** when a reply lands out of view, a pill at the bottom edge of the window says the agent replied, with a Show button. It is centred in the space left of the toasts' column, never over the toasts' bottom right corner, and below 40 rem of width it spans the bottom edge while the toasts rise above it, so neither covers the other. `surface`, `full` radius, Elevation 3, `body-sm`. It is not a toast: a toast means another page needs you; the pill means "here, on this page". Its words are hidden from screen readers: one visually hidden polite status says "The agent replied" once per arrival, in view or not, and stays quiet as the count goes down. Show is named "Show the agent's reply" and brings the waiting reply itself into view; for a reply to a comment it scrolls the comment's highlight or its item's marker into view and pins its card with focus inside, or opens the card beside the comment's index row when it has no highlight. A reply to a comment is in view while it can be read in its open card or its index row is in view. For your Asks it is the Ask pill (see Comments). A page view always keeps room below its last control, so the pill never covers Send and nothing shifts when the pill comes or goes, not even as you type, and what Tab or an arrow key moves focus to stops above it. While a compose box holds the bottom sheet the pill has no Show, since no thread can open behind it. It doesn't print. It never takes focus, and nothing but Reply, Clear, Show and Hide, and the comment controls (Comment, a marker's Enter, a card's Reply, Show in the Comments index), scrolls the page or moves focus. If it goes while focus is on it, focus moves to the thread it last stood for, without scrolling, rather than falling to the page; if only the focused button goes, focus moves to the pill's other one.

### Comments

Comments work on every page type, open, locked or closed: on the agent's text of a page's items (the summary, a question or an option, a change, a plan section, a draft, a step, a block, the result) and on a report's body. Labels, tags, counters, controls, the page's title, its status line and your own text take none, and a preview draws none. Comments are drawn on the text and beside it, never in it: the highlights are CSS Custom Highlights, and the rings and markers sit in a comment layer over the page's article, outside a report's shadow root, so the page's text never changes.

- **Item icon:** every item carries one icon button, Comment, inside its top right corner, on the line of its title or first words: a 28 px square, `sm` radius, no edge, a 16 px icon in `muted`, `ink` on `stripe` under the pointer (on `surface` where the ground is `stripe` already: an option card under the pointer, a diff's header). It shows while the pointer is over the item, focus is on it or its box is open, and only the innermost item under the pointer shows its own, so an option never brings up its question's. Where the main pointer can't hover it always shows, 40 px square. Showing it moves nothing. Nothing but an image block's picture ever lies under it or its margin, shown or not: an item with a head keeps room for it there; in one without, such as the summary, a step or a text block, the first line or two wrap round it and the item marker's place beside it; and a table, or the code or table a text opens with, in a list or a quote too, starts on the line below it. In a window under 29 rem a diff's header gives it its first line with the path, and has its counts, Split and Copy on a second. It has a 6 px margin at its sides, all round on an option, and neither ever picks the option; the rest of the card picks as before. Over a picture it stands on `surface`. It doesn't print. It has a tooltip, "Comment", one shared by every item's, and is named "Comment on " and the item's name. "Other", a step whose id is over 200 characters, an image without a caption and a preview have none.
- **Icons from the keyboard:** an item's icon is one Tab stop. In a question, or a block page's choice, the question's and its options' share one: Up and Down move between the question and its options, Home and End to the ends. The radios keep their own arrows, and Change Answer never puts focus on an icon. Focus on an icon stays with its item when a new version or live state moves it, without scrolling, and goes to its question's icon, or else the page's heading, when the item is gone. Where another item is drawn in the same place, focus stays on the icon it was on.
- **Ask:** a comment made when the page still had an Ask button of its own, or in a tab open since then. There is no way to make a new one: a question is a comment like any other, and the agent tells it by its words. An Ask's thread is a comment's, with the Ask tag (`tag`) on the comment in its card and on its row in the Comments index.
- **Ask pill:** the reply pill, in the same place and look, follows the Asks on the page while they last. There is no toast, notification or sound. It has these forms, the first that applies:
  - Replies you haven't seen, not all to Asks: the reply pill's words and Show.
  - Answers you haven't seen: "The agent answered", or "The agent answered in N threads", with Show and Hide.
  - An Ask still waiting, whether on its way, held or taken: "Waiting for the agent's answer", or "Waiting for N answers", with Hide. It never says the agent is working on it, which the page can't know. An Ask that is set aside or refused stops waiting, and its row in the Comments index says why. A refused reply on it doesn't stop the wait.

  An answer counts as seen once it is in sight in its open card or you press Show, which scrolls the card to it. A card scrolled away or under a dialog isn't enough, nor is its row in view, since the pill is your cue. An unread answer is still there when you leave the page and come back in the same tab. Hide puts the pill away on that page, in that tab, until you reply in an Ask's thread there or a reply comes; a reload brings it back. The pill's words describe Hide to screen readers. The hidden status says "The agent replied" once when the answer comes, and nothing for the wait.
- **Idle:** the comment's text on the `highlight` wash, in `ink`. Two comments on the same words share the wash.
- **Hover:** with the pointer over a highlight, the hover ring: 2 px of `waiting` around each of its line boxes, measured per line so it never covers a chart or a code view's line numbers, header or buttons. Where highlights overlap, every one under the pointer is ringed. The ring shows only after a real pointer move, never while a button is held down for a selection.
- **Pinned:** the ring stays and the pinned underline, 2 px `ink`, is drawn under the text through a second highlight painted over the first. Ring alone is hover; ring and underline is pinned.
- **Markers:** every highlight has one, at the top right of its last line box, raised like a footnote mark: a 12 px icon in a 16 px button. A comment awaiting the agent shows a `waiting` clock; one with a reply you haven't seen, an 8 px `primary` dot; otherwise the marker draws nothing until it has focus or the pointer is on its highlight or on it, when it shows an `ink` speech bubble; drawing nothing, it lets the pointer through to the text under it. It sits high enough that its box ends above the middle of a line of body text, so a press on the next character selects even while it shows. Markers within 12 px of each other are set side by side in the order of their text. A marker whose text is scrolled out of a code view hides until it is back. Each is a button named "Comment: ", the quote's first 80 characters and the state ("Not Delivered", "Taken", "Replied", "Set Aside", "Not Sent (code)", or "Reply Not Sent (code), waiting for the agent" when only your reply was refused and the agent still has the comment), then "new reply" while it has a reply you haven't seen, after the form or the report, the Comment control and the compose box in the tab order.
- **Item marker:** an item whose comments have no highlight, being on the whole item or Outdated, has one marker for them all, just left of its icon: 16 px high, `surface`, `full` radius, a 1 px edge. It stands across the item's top edge, a little higher where words follow close under the edge. In an item with no head (the summary, a step, a text block) it stands beside the icon instead, in room always kept for it. So it covers no words, link, highlight or icon, and nothing moves when it comes or goes. It shows its comments' state in the other markers' icons and colours, an unseen reply first, and its idle speech bubble always. From two comments up it is 30 px wide with their number in `ink` semibold 11 px, "9+" past nine. When all of them are Outdated its edge is dashed and it is `muted`. It is named "Comment: ", the item, "N comments" from two up, the states, "Outdated" when all are, and "new reply" when there is one, and comes before the markers of the item's words in the tab order. Near a highlight's marker it is the one that gives way, so both can be pressed. Focus on it shows all its comments in the hover card; a press pins the first, and another press closes it. An item out of sight has none.
- **Outdated:** a comment whose words are gone or changed has no highlight. Its item's marker stands for it; with the item gone too, or for a comment on a report's body, only its row in the Comments index does.
- **Sending:** a comment is painted, Not Delivered, as soon as it is sent, and stays painted while the service stores it and the page reads it back. One the outbox gave up on is not painted.
- **Comment control:** once a selection in text that takes comments is finished (the mouse or pen is released, a key is released with Shift up, or a touch selection has not changed for 400 ms), a small floating group, "Comment on the selection", appears just after the end of the selection's last line box, its top level with that line: `surface`, a 1 px `line` edge, `md` radius, Elevation 3, holding one icon, Comment, as an item's, with its tooltip. Nothing shows while a button is held down. Where it would leave the window it flips to the left of the end and drops below the line, so it never covers the selected text; in a window under 40 rem it always sits below the line, clear of the system's selection menu. A selection across several texts, such as an option's summary and its cons, is cut to the first one, and the control stands at the end of that. Text that isn't drawn, such as folded lines after the last one shown, is left off a selection's ends. Over 500 characters it holds "Comments can quote at most 500 characters." instead. Pressing it keeps the selection. While it shows and focus is in no control or box, Tab goes to it first, on any page. A changed or cleared selection, or Escape, takes it away. A polite status says "Comment available" when it appears.
- **Compose box:** Comment opens a box in the control's place, hanging under the selection's end, or under the item icon that was pressed, and kept inside the window: `surface`, a 1 px `line` edge, `lg` radius, Elevation 3, 26 rem wide (the page card's width). Top to bottom: "Comment" in semibold `body-sm`; the quote, or the whole item's name, on one line in `muted` `body-sm` beside a 3 px `highlight` edge, cut with "…" (the whole quote is its tooltip and the box's description); a three-row text box named "Comment"; the counter ("n / 4,000", in `danger` once over) with Cancel and Send (Primary); and the hint "Enter to send, Shift with Enter for a new line", which describes the text box. Enter sends, Enter with any modifier adds a line, and an input method's Enter is left to it, as in the message box; Send is off for blank or overlong text. Escape or Cancel closes it without sending, and the selection and the control come back (not when focus goes back to a text box, which needs the caret); focus goes back to where it was before Comment was pressed, or to the control when that was pressed from the keyboard (sending then leaves the caret at the quote's end). Send opens the comment's thread card in the box's place, without moving focus into it, or in the bottom sheet, which takes focus. A box opened from an item's icon always gives focus back to that icon, on Send too, or, once its item has gone from the page, to its question's icon or else the page's heading. If a new version has moved the item, it is the item's icon where it now stands. The control and the box follow their text when the window is resized. A click outside it closes it while it is blank, leaving focus where the click puts it, and leaves it open once it has text. Sending says "Comment sent" in the status. Comment pressed on a newer selection or an item while the box is open moves the box to it, keeping what you wrote, so selecting again to widen or narrow the quote loses nothing. It opens with focus in its text box and only as far into view as it needs. Nothing an agent does closes it, and it moves only with its text, as a pinned card does.
- **Thread card:** a comment's thread, behind its highlight: `surface`, a 1 px `line` edge, `lg` radius, Elevation 3, scrolling inside past 60% of the window's height. It is 26 rem wide (the page card's), 44 rem in a window of 90 rem or more and 52 rem from 120 rem, where the page's column widens too, on hover and pinned alike. Top to bottom: "On" in `muted` and the quote in semibold `body-sm` on one line, with the pin button. A quote too long for its line is cut with "…" and is a button (`stripe` on hover, its whole text its tooltip and its name): pressed, it shows the whole quote, starting under that line at the card's full width, 8 lines of it (160 px), fewer in a window under 640 px high, before it scrolls, and pressed again it cuts it. One that fits is plain text. Only your press opens or cuts it, and another thread stepped to starts cut. Then your comment ("You", or the Agent tag on one an agent made, when it was made, the text as written); the agent's replies, indented beside a 2 px `control` rule, marked with the Agent tag and drawn as the same Markdown as summaries; your reply-backs with their state. An entry not stored yet shows its state where its time would be. Where highlights overlap, the card lists every thread under the pointer, each with its own pin. It never covers the text it belongs to. One that Send opened stays inside the window: near its bottom edge it is held by its own bottom edge and grows upward as replies come, and where it would cover its text it goes above or below it, on the side with more room and no taller than that. A comment that was refused keeps its card, with Not Sent and Dismiss, and Dismiss gives focus to the message box.
- **Top line:** the quote's line, with Previous and Next and the pin or close button, stays at the card's top, on `surface` from edge to edge, while the thread scrolls under it, in the bottom sheet too. In a card listing several threads each line stays while its own thread shows. What you Tab to in the card stops below it.
- **Hover card:** after 300 ms of pointer rest on a highlight that began with a real move, or at once when its marker takes focus. Below the highlight's last line, or above its first when there is more room there, held by its bottom edge so a reply that lands grows it upward, away from the text. It stays while the pointer is on the highlight or the card, and goes 250 ms after the pointer has left both, when focus leaves the marker and the card, or on Escape. It is a preview, with no dialog role, describing its marker. One at a time; it adds nothing for a thread that is pinned.
- **Pinned card:** a single click on the highlight (not a drag, a double-click or a click on a link or a control; where highlights overlap, the shortest quote's; in an option it never picks, double-clicks included, while the rest of the card does), the card's pin ("Pin thread", `pin` icon), or Enter or Space on the marker keeps the card open (in the bottom sheet under 56 rem), docked at the page column's right edge, or the report's for a comment on its body (less `md`), its top level with the highlight's first line, or below the highlight's last line if it would cover it. It is a non-modal dialog named "Thread: " and the quote. From the keyboard focus moves into it; a click leaves focus where it was. It closes from its close button ("Close thread", `dismiss` icon), a second click on the highlight, Enter on the marker again, Escape, a click outside it, or pinning another thread. Focus that was in it goes back to the marker, or to its item's marker or its index row when a new version has left its text unfound and the marker is gone; after a click outside, it stays where the click put it. One at a time. It is placed when it opens and when the window is resized, and scrolls with the page; a reply grows it downward, or upward when it is held by its bottom edge. When the page changes around it, as with a new version, it moves as far as its words do, or its item once they are gone, and stays inside the window if it was in it. Nothing else the agent does moves it, and nothing the agent does closes it.
- **Click outside:** a click or tap that begins and ends outside every comment surface, moving 4 px at most, closes the pinned card or the sheet, and still does what it does on the page. A drag, a click with Shift, a press from the keyboard, and one on the reply pill or in a dialog, the finder or a popover don't count, so you can select words beside an open thread. A click on another highlight pins that thread instead.
- **Previous and Next:** a card pinned from an item marker with several comments says "1 of 2" in `muted` on the quote's line, then has two icon buttons, Previous and Next (a chevron each way, named and with a tooltip), before the close button, which keeps its corner. They show another comment in the same card and keep focus. That line is 32 px high with or without them, in the sheet too, and a cut quote is cut sooner to give them room, while one shown whole starts under that line. So when a new version gives the item a second comment while the card is open, they appear and nothing in the card moves. At either end the button is `aria-disabled`, not disabled, and they stay while the card is open, so nothing an agent does takes focus from them.
- **Replying in a card:** once a comment you made is stored, the card ends with Reply (Secondary), beside the thread's state ("Not Delivered" or "Taken") until the agent has replied. On a comment an agent made it shows the state and no Reply. Reply opens the compose box's parts inside the card, without the quote: a text box named "Reply", the counter, Cancel and Send, and the hint, with the same keys. Send hands the reply to the agent in that thread and says "Comment sent"; the reply shows in the card with its state, not under the message box. Send and Cancel give focus back to Reply. A reply with text in it outlives its card: closing the card, or the compose box taking the sheet, keeps it for when the thread is pinned again. A reply the outbox gave up on says "Not Sent (code)" with Dismiss; the comment keeps its highlight and marker.
- **Comments index:** when a page has comments, Answers and Messages starts with "Comments (N)", then "Messages" over the message rows; without comments it is drawn as before. Both sub-headings in `muted` semibold 12 px capitals. The index is one box, `surface` with a 1 px `line` edge, `lg` radius and Elevation 1, holding a row per comment, stored or still on its way: the quote beside a 3 px `highlight` edge, then the comment in `muted`, each on one line cut with "…"; the state in `body-sm` words, with the `waiting` clock while the agent has it to answer, or the `primary` dot (and semibold words) for a reply you haven't seen; and Show, a `primary` text button named "Show: " and the quote. An unseen reply is said in words too ("new reply", to screen readers). Rows follow the page's order, an item's own comments before those on its words, whichever version a comment was made on, then those with no place on it: the version shown first, then the others, newest first. Beside its state a row says "Made on version N" when that isn't the version shown, and why it has no highlight: "Outdated" when its words are gone or changed, "Not shown now" when they are only out of sight, by a condition or in a folded group. Show opens the folded groups around the item first, and the item's own, then code or a diff file closed over the words, so the highlight and its card are both in view. With neither a highlight nor an item marker to go to, it opens the card docked level with the row. A comment the outbox gave up on says "Not Sent (code)" with Dismiss, named "Dismiss: " and the quote, beside Show; so does a reply it gave up on, in the marker's longer words, with the clock, while the agent still has the comment. A long state wraps at 15 rem. Show scrolls the highlight, or the item marker, to the middle of the window (under 56 rem, to the middle of the part above the bottom sheet) and pins its card with focus inside. The comment keeps at least 10 rem of the row. Below 48 rem the quote and the comment each take the row's width, with the state and Show under them.
- **Bottom sheet:** in a window under 56 rem a pinned thread opens in a bottom sheet instead of the docked card, and under 40 rem the compose box does too. It lies across the window's bottom edge, full width: `surface`, a 1 px `line` top edge, `lg` top corners, Elevation 3, at most 70% of the window's height and scrolling inside, with a grab bar in `control` drawn for looks only and a close button ("Close", `dismiss` icon) on its first line that stays in sight as it scrolls. It is a non-modal dialog named as the card it replaces ("Thread: " and the quote) or the compose box. Opening it moves focus into it; Close, Escape or a tap on the page above closes it (a compose box with text in it stays open on a tap), and focus goes back as the card's or the box's would. While it shows, the reply pill and the toasts sit above it, and the page keeps room at its foot so whatever you scroll or Tab to stops above it. A window that crosses 56 or 40 rem (a resize or a zoom) moves an open box or pinned card between its place and the sheet with its text, caret and focus kept. Hover cards still show from 40 rem up; under 40 rem none shows, a tap on a highlight opens its thread in the sheet (unless a compose box with text in it holds it), and the Comment control sits below the selection's last line, where the system's selection menu isn't.
- **Escape:** each press closes one comment surface: the one focus is in, or else the hover card, the compose box, a card's reply box, the pinned card, then the Comment control, in that order. An Escape a dialog, the finder or a text box takes is left to it.
- **Following the text:** rings and markers move with the text when the window is resized, a fold or file opens, Split is pressed, a code view scrolls sideways, the report is drawn or coloured again, or a chart is redrawn from live state. None of these moves the page.
- **On paper:** an open card, compose box or sheet doesn't print, nor do the item icons, the control, item markers and the pill.

### Banners

Full-width notices at the top of a view (offline, unpaired, a run in progress). `surface` with a `control` edge and `md` radius; an error banner uses `danger` text and a leading icon.

When a new version is picked from your last answer, a banner above the form says which version the picks came from and asks you to check each item before you submit. While that earlier answer is read, a `muted` banner says it is being checked.

### Skeletons

Until data arrives, every view shows its own shape in grey blocks rather than a spinner: the list shows its heading row and six striped skeleton rows (title, repo and age blocks) with a visually hidden "Loading pages" status (below 48 rem the rows stack and the heading row is hidden, as in the list), or in Cards six skeleton tiles; the page view a header and three card skeletons; the finder five rows; the page card the preview skeleton; Settings one line in each card. Blocks are `stripe` on `surface`, or `line` on striped rows. They shimmer gently, and stand still under reduced motion.

### App Icon

The mark is "With a Desk Lamp": a small office desk seen from the front, on a rounded `bar` navy tile with a thin lighter-navy edge. A long `on-bar` desktop stands on two splayed legs. On it, to the right, sits a monitor drawn as a thick `mark` periwinkle outline around a darker screen, on a short stand and foot; to the left, an `on-bar` desk lamp on a jointed arm leans toward the monitor, its shade lit from beneath by an amber `bar-waiting` bulb. A second amber dot sits on the monitor's top-right corner like a notification badge, cut out from the frame by a navy ring: something is waiting for you.

Below 24 px the detail turns to mush, so a simpler small mark takes over: the lamp goes, the monitor becomes a solid `mark` block on a stand, the desk a thick bar on two short legs, and the amber badge stays, larger.

Masters are `web/src/assets/app-icon.svg` (64 × 64) and `app-icon-small.svg`. The browser links both as tab icons from `/assets/` (`sizes="any"` and `sizes="16x16"`). The notifier helper carries the same mark as `macos/notifier/AppIcon.icns`, which `macos/notifier/make-icon.sh` renders from the masters (the small mark for the 16 and 32 px images).

The browser icons fill their canvas edge to edge; the notifier's `.icns` follows the macOS app icon grid instead, at every size: the tile is 824/1024 of the canvas, centred, over a soft shadow, so it sits the same size as system icons.

### Menu Bar

The menu bar item is a one-colour template image of Lucide's `lamp-desk`, at 18 pt: `web/src/assets/menu-icon.svg`, which `macos/notifier/make-icon.sh` renders to `macos/notifier/MenuIcon.png` (18 px) and `MenuIcon@2x.png` (36 px). macOS tints it to suit the menu bar, light or dark, so it carries no Blueprint colour and none of the app icon's detail. While pages wait, their count sits beside it as the item's title in the system font ("99+" above 99), with nothing at 0; while the service isn't running the image is greyed and the count goes. Its accessibility label is "Agent Office, N waiting" or "Agent Office, not running".

The menu follows macOS, not Blueprint: it has the system's font, colours, highlight, and light and dark look, and no Blueprint tokens apply. Every item but Check Now is a standard one, which macOS draws and makes work with the keyboard and VoiceOver. Agent Office gives these only plain text: section headers, items with check marks, a page's age as a trailing badge, and a second line under the last install. Before macOS 14, ages are appended to the title and headers are plain greyed items; before 14.4, the second line is appended too. Agent-written page titles are cleaned to one plain line before they become item titles. The Quit confirm and error alerts are macOS alerts too.

Agent Office draws Check Now itself, because choosing a standard item closes the menu, and Check Now keeps it open to show the result in place. It shows its "Checked …" time where a badge would sit, on every macOS version. A drawn item must pass for a standard one: the same font, colours, spacing and highlight, in light and dark; greyed when disabled; reached with the arrow keys and chosen with Return or Space; and read and pressed by VoiceOver as one item. Draw another only with the owner's yes, and only when a standard item can't do the job, never for looks; name it here with its reason.

## Do's and Don'ts

- Do take every colour from a `--ao-*` property; don't write a hex, `rgb()`, `hsl()` or colour name in `app.css`, `report.css`, `highlight.css` or a component style.
- Do keep amber and yellow for things that wait on the person and for an answer that is stuck; don't use them for decoration or warnings that need no action.
- Do give every icon-only control an accessible name and a tooltip; don't let a tooltip hold the only copy of information.
- Do keep every row's fields in their fixed columns; don't let a badge's word width push the next field.
- Do let every box span the column and keep the text inside it at `text-max`, with tables and code taking the rest; don't widen text past the laptop measure or narrow it below, and don't stop a box short of the column's edge.
- Do leave the system's selection menu alone; never prevent `contextmenu` or `selectstart` on text a person can select.
- Do open dialogs, cards and the finder only from the person's own pointer, key or click; don't open, focus, scroll or navigate in response to an agent's event.
- Do show a skeleton of the view while it loads; don't show a bare spinner or an empty list that looks final.
- Do turn off every transition and animation under reduced motion.
- Do animate an agent's changes only in the card grid, and only as its tiles and sections moving, arriving or leaving; don't add motion anywhere else that follows an agent's event.
- Do check a new colour pair against the contrast rules in both modes before using it.
- Do keep one y axis per chart; for two measures, draw two charts.
- Do name every series in the legend, the hover box and the table; don't leave colour as the only way to tell series apart.
- Do take series colours in order; don't cycle them or pick one by taste.
- Do use series colours only for chart marks and their swatches; don't use them for text, borders or UI state.
- Do draw block pages only from these tokens and components; agents choose no colours, sizes or styles, and a block page carries none.
- Do keep callouts inside the page body; don't give one a banner's or toast's place, edge, shadow or dismiss button.
- Do use `caution` only for the warning callout and `alert` only for the warning on an agent's icon; don't use amber for a callout.
- Don't add a second accent colour, gradients or heavy shadows.
