## ADDED Requirements

### Requirement: Mock-Up Thumbnails on Cards
An option card (options, plan and draft questions, block `choice` and `multi` inputs) and a decisions-page ask card whose item has `images` SHALL show its first frame as a thumbnail under the card's heading line, scaled to fit its box with its shape kept, and, when there are several frames, how many. Items without `images` SHALL look as they do today, and cards SHALL keep their stacked layout.

#### Scenario: Thumbnails on every kind of card (`thumbnails_draw_on_options_asks_and_block_inputs`)
- **WHEN** an options page, a plan page, a decisions page and a blocks page with `choice` and `multi` inputs are opened, each with images on some items
- **THEN** each item with images shows its first frame drawn on a canvas, items without images show none, an item with three frames says so, and the cards are still one above the other

### Requirement: The Thumbnail Is the Enlarge Button
The thumbnail SHALL be a button named for the item ("Enlarge mock-up of <name>") and described by the first frame's `alt`. Pressing it SHALL open the full-size view on that item and SHALL NOT pick the option.

#### Scenario: The thumbnail opens, not picks (`thumbnail_click_opens_the_view_without_picking`)
- **WHEN** you click an unpicked option's thumbnail, close the view, then click the same card's text
- **THEN** the first click opens the full-size view and leaves the option unpicked, and the second picks it

### Requirement: Changed Mock-Ups Mark Their Item
A new version that changes an item's `images` SHALL mark that item changed, as any other change to the item does.

#### Scenario: Changed images mark the option (`changed_mockup_marks_its_option_changed`)
- **WHEN** a new version of an options page swaps one option's image for another and leaves the rest
- **THEN** that option's question carries the Changed mark and no other does

### Requirement: Image Blocks Drawn
A blocks page SHALL draw an `image` block as its first frame at the column's width (never wider than the image itself), with its `caption` as plain text under it, and a button per frame when there are several. The block's name SHALL be its `caption`, else its first frame's `alt`. The image SHALL be a button ("Enlarge mock-up of <name>") that opens the full-size view, headed by that name, with nothing to step to and no Pick This.

#### Scenario: Image block (`image_block_draws_with_caption_and_frames`)
- **WHEN** a blocks page with an image block of two labelled frames and a caption holding `<b>x</b>` is opened
- **THEN** the first frame draws, the caption shows `<b>x</b>` as text, the second frame's button shows the second frame, and the image, named "Enlarge mock-up of <b>x</b>", opens the full-size view headed `<b>x</b>` as text; a second image block with no caption takes its name from its first frame's `alt`

### Requirement: Full-Size Mock-Up View
The full-size view SHALL be a modal dialog opened only from the person's own click or key press. It SHALL show the item's name as its heading, the current frame scaled to fit the window (never above its own size), the frame's `alt` as a visible caption that names the image, a button per frame named by its `label` (pressed for the frame shown), and Close. Escape, Close and a click on the backdrop SHALL close it.

#### Scenario: Image fits the window (`full_size_view_fits_the_window`)
- **WHEN** a 4,000 by 1,000 image and a 200 by 100 image are opened in a 1,280 by 800 window
- **THEN** the first is drawn no wider than the dialog's content box with its shape kept, and the second at 200 by 100 CSS pixels

### Requirement: Stepping and Frames in the Full-Size View
When the item's question, ask list or block input has other items with images, the view SHALL show Previous and Next and the item's place ("2 of 3"). Left and Right SHALL step to the previous and next item that has images, in page order, without wrapping; keys 1 to 4 SHALL switch to that frame; each item SHALL open on its first frame. Each step SHALL announce the item's name and place through a polite live region. On close, focus SHALL return to the thumbnail of the item shown last.

#### Scenario: Step and switch (`full_size_view_steps_options_and_switches_frames`)
- **WHEN** you open the second of three options with images (the first has two frames, a fourth option has none), press Left, press 2, press Right three times, then Escape
- **THEN** the view shows option two, then option one's first frame, then its second frame with that frame's button pressed and its `alt` as the caption, then option two, then option three, and stays on three (the option with no images is skipped), the view's polite live region reads the name and place of each item stepped to, and after Escape the view is closed with focus on option three's thumbnail

### Requirement: Agents Never Move the Full-Size View
Nothing an agent does SHALL open, close or step the view, or move focus. A new version while it is open SHALL leave it on the same item id, redrawn, when that item still has images; otherwise the view SHALL stay open, say the mock-up was removed in a new version, and offer only Close.

#### Scenario: A new version under the view (`full_size_view_follows_a_new_version`)
- **WHEN** the view is open on option `b`, the agent publishes a version that changes `b`'s image, and then one that removes `b`'s images
- **THEN** the view stays on `b` showing the new image, then says the mock-up was removed in a new version and offers only Close, and focus never moves until you close it

### Requirement: Pick This in the Full-Size View
When the item is an option whose control is enabled (not closed, not read-only while the agent works, not a preview), the view SHALL show Pick This. For a single pick it SHALL select the option, as clicking its card would; in a `multi` input it SHALL toggle the option within the input's limits. Its name SHALL stay Pick This, with `aria-pressed="true"` while the option is picked. The view SHALL stay open. With the control disabled, or for an ask or an image block, there SHALL be no Pick This.

#### Scenario: Pick from the view (`pick_this_selects_the_option_from_the_view`)
- **WHEN** on an open options page you open option two's view, press Pick This, step to option three, close the view, and send
- **THEN** after Pick This the button still reads Pick This with `aria-pressed="true"` and option two's radio is checked behind the dialog, option three's view offers Pick This unpressed, and the answer sent names option two

#### Scenario: Not while the page can't be answered (`pick_this_hidden_when_not_answerable`)
- **WHEN** the view is opened on a closed options page, on a page read-only while the agent works, on a decisions-page ask and on an image block
- **THEN** none of them shows Pick This, and stepping still works

### Requirement: Images Fetched With the API Header
The UI SHALL fetch an image's bytes from Page Image Route with the `X-Agent-Office: 1` header and same-origin credentials, decode them in the page and draw them on a canvas: a thumbnail decoded at its drawn size, the full-size view at the size it shows, sharp at the screen's pixel ratio. Bytes SHALL be fetched once per page view and kept in memory only, except as Replaced Images Are Let Go says, and decoded images SHALL be released when their view goes.

#### Scenario: One fetch per image (`each_image_is_fetched_once_per_page_view`)
- **WHEN** an options page whose three options share one image is opened and one of them is opened full size
- **THEN** the image's route is requested once, with the header

### Requirement: Replaced Images Are Let Go
When a new version of the page arrives, the UI SHALL let go of the bytes of every image that version doesn't use. An image a later version brings back SHALL be fetched again.

#### Scenario: A replaced image is let go (`replaced_image_is_let_go_and_fetched_again_if_it_returns`)
- **WHEN** the full-size view is open on an option's image, a new version drops that image, and the next version brings it back
- **THEN** the view says it was removed, then draws it again from a second fetch, and the image every version kept is fetched once

### Requirement: Decodes Run One at a Time
Every decode in a page view, for a thumbnail, an image block or the full-size view, SHALL run one at a time: the next SHALL start only after the current one has made its drawn bitmap and released the full-size one. A decode for the full-size view SHALL run next, ahead of any thumbnail decode still waiting.

#### Scenario: One decode at a time (`decodes_run_one_at_a_time`)
- **WHEN** three thumbnail decodes are queued against a stubbed `createImageBitmap` that resolves only when told, and then a full-size view decode is queued
- **THEN** the second full decode doesn't start until the first has resized and closed its full bitmap, and the view's decode runs right after the one running, before the two thumbnails still waiting

### Requirement: Missing or Failed Images
A 404 from Page Image Route SHALL draw "Mock-up no longer kept" with the `alt` as text, and the enlarge button disabled. Any other failure SHALL draw "Mock-up didn't load" with Try Again, which fetches once more. When a new version of the page arrives, an image that answered 404 SHALL be fetched again; one that failed another way SHALL wait for Try Again.

#### Scenario: Missing and failing images (`missing_or_failing_image_says_so`)
- **WHEN** an image's route answers 404 and another's answers 500 once and then 200
- **THEN** the first shows "Mock-up no longer kept" with its `alt` and a disabled enlarge button, and the second shows "Mock-up didn't load" until Try Again draws it

#### Scenario: A new version looks again (`missing_image_is_looked_for_again_on_a_new_version`)
- **WHEN** one image answers 404 and another 500, and then a new version uses both and their routes answer 200
- **THEN** the first is drawn with its enlarge button enabled, and the second still offers Try Again

### Requirement: Mock-Ups in Previews
Page cards, grid tiles and finder previews SHALL never fetch or decode an image: where a thumbnail or image block would be, they SHALL draw an image icon and the word "Mock-up", inert like the rest of the preview.

#### Scenario: Previews never load images (`previews_never_load_mockups`)
- **WHEN** an options page with images and a blocks page with an image block are shown in the page list, their page cards are opened, the Cards layout is shown and the finder previews each
- **THEN** each shows the image icon where the thumbnails or the image block would be, and no request is made to any image route

### Requirement: Mock-Up Interface Text Marked
These SHALL carry `data-ao-ui`, so a later comment anchor skips them: the thumbnail's hidden `alt` copy, the frame count, the frame buttons, Previous, Next, Pick This, Close, the place ("n of m"), the live region, the status texts "Mock-up no longer kept", "Mock-up didn't load" and "This mock-up was removed in a new version.", Try Again, and the preview's "Mock-up".

#### Scenario: Interface text marked (`mockup_interface_text_is_marked`)
- **WHEN** an options page is opened with one image drawn, one answering 404 and one failing, its full-size view is opened and stepped, the page is previewed in the finder, and a blocks page with a captioned image block is opened
- **THEN** every one of those elements present carries `data-ao-ui`, and the agent's `alt` shown as the view's caption and an image block's caption do not

### Requirement: Mock-Up Accessibility
Each drawn image SHALL be a canvas with `role="img"` named by its `alt`, except inside a thumbnail button, where the button carries the name and the `alt` describes it. Every control SHALL work from the keyboard with a visible focus mark, and axe SHALL find nothing serious or critical, in light and in dark.

#### Scenario: Axe over mock-ups (`a11y_mockups_light_and_dark`)
- **WHEN** an options page with thumbnails, a blocks page with an image block with a caption and one without, and the open full-size view with Pick This are checked in light and dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard path (`mockup_view_works_from_keyboard`)
- **WHEN** you Tab to a thumbnail, press Enter, press Right, Tab to Pick This, press Space, then press Escape
- **THEN** the view opened, stepped, picked the option, closed with focus on the thumbnail of the option shown last, every focused control showed a focus mark, and each element of Mock-Up Interface Text Marked's list that the path reached carries `data-ao-ui`

## MODIFIED Requirements

### Requirement: Change Answer
The read-only form SHALL offer a Change Answer button that unlocks it at once, starting from your submitted picks, and moves focus to the first choice or text box in sight. A button that shows content, clears or resets SHALL NOT take it. With every one folded away, focus SHALL go to the first group's toggle, before the page's note.

#### Scenario: Change Answer unlocks early (`change_answer_unlocks_the_form`)
- **WHEN** the form is locked and you press Change Answer
- **THEN** the choices are enabled with your picks still chosen and focus is on the first choice, Submit stays off until you change one, and after a change the Submitted tag stays on the pick you sent; pressing Change Answer while it is unavailable does nothing

#### Scenario: Folded questions take focus (`change_answer_takes_the_group_when_every_input_is_folded`)
- **WHEN** a block page opens with a code block, its only input is in a folded group, the page's note is on, and you press Change Answer
- **THEN** focus is on that group's toggle, not the code block's Copy or the note
