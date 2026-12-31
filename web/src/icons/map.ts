import {
  Archive,
  ArrowLeft,
  ArrowUpDown,
  Bell,
  Blocks,
  BrushCleaning,
  Check,
  ChevronDown,
  ChevronRight,
  CircleAlert,
  CircleCheck,
  CircleStop,
  Clock,
  Clock3,
  Copy,
  FileText,
  Funnel,
  Image,
  Inbox,
  Info,
  Layers,
  LayoutGrid,
  List,
  ListChecks,
  ListOrdered,
  MessageSquare,
  MessageSquarePlus,
  Moon,
  OctagonAlert,
  PenLine,
  Pin,
  PinOff,
  Search,
  SlidersHorizontal,
  SquareArrowOutUpRight,
  SquareCheckBig,
  Table2,
  Trash2,
  TriangleAlert,
  Unplug,
  X,
  type IconNode,
} from 'lucide'
import type { PageType } from '../types'

/**
 * Every icon the UI draws, by what it means (add-visual-identity D5).
 * Components name an icon here, never a Lucide export, so a change of picture
 * is one line.
 */
export const ICONS = {
  // Page types.
  options: ListChecks,
  decisions: SquareCheckBig,
  plan: ListOrdered,
  draft: PenLine,
  checks: CircleCheck,
  work: Table2,
  report: FileText,
  blocks: Blocks,
  // Navigation and tools.
  allPages: Layers,
  waitingOnYou: Inbox,
  settings: SlidersHorizontal,
  find: Search,
  filter: Funnel,
  sort: ArrowUpDown,
  dropdown: ChevronDown,
  back: ArrowLeft,
  // Layout switch.
  layoutList: List,
  layoutCards: LayoutGrid,
  // Actions.
  pin: Pin,
  unpin: PinOff,
  delete: Trash2,
  message: MessageSquare,
  open: SquareArrowOutUpRight,
  clearClosed: BrushCleaning,
  dismiss: X,
  stop: CircleStop,
  // What you had typed, to copy, and just copied (change-page-type D11).
  copy: Copy,
  copied: Check,
  // States.
  waiting: Bell,
  closed: Archive,
  unattended: Moon,
  stale: Clock,
  // Block pages: callout tones, an invalid value, a folded group.
  calloutInfo: Info,
  calloutWarning: TriangleAlert,
  calloutRisk: OctagonAlert,
  invalid: CircleAlert,
  expand: ChevronRight,
  // Comments (add-comment-popover D7, add-comments-everywhere D3): Comment, a focused idle marker, the awaiting clock.
  comment: MessageSquarePlus,
  'comment-idle': MessageSquare,
  'awaiting-reply': Clock3,
  // A mock-up's place in a preview (add-option-mockups D20).
  mockup: Image,
  // The live connection is down, in a narrow top bar (fix-narrow-nav D6).
  reconnecting: Unplug,
  // An idle session nothing listens for, and the warning over it when an answer is stuck (add-listening-display D1, D9).
  'not-listening': Unplug,
  undelivered: TriangleAlert,
} as const satisfies Record<string, IconNode>

export type IconName = keyof typeof ICONS

/** The icon for each page type. */
export const PAGE_TYPE_ICONS: Readonly<Record<PageType, IconName>> = {
  options: 'options',
  decisions: 'decisions',
  plan: 'plan',
  draft: 'draft',
  checks: 'checks',
  work: 'work',
  report: 'report',
  blocks: 'blocks',
}

/** A page type's own name: "Plan". */
export function pageTypeWord(type: PageType): string {
  return `${type.charAt(0).toUpperCase()}${type.slice(1)}`
}

/** A page type's icon name for assistive technology and its tooltip: "Plan page". */
export function pageTypeName(type: PageType): string {
  return `${pageTypeWord(type)} page`
}
