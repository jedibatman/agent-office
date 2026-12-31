## MODIFIED Requirements

### Requirement: Mock-Up Thumbnails on Cards
An option card (options, plan and draft questions, block `choice` and `multi` inputs) and a decisions-page ask card whose item has `images` SHALL show one frame, its cover or else its first, as a thumbnail under the card's heading line, scaled to fit its box with its shape kept, and, when there are several frames, how many. Items without `images` SHALL look as they do today, and cards SHALL keep their stacked layout.

#### Scenario: Thumbnails on every kind of card (`thumbnails_draw_on_options_asks_and_block_inputs`)
- **WHEN** an options page, a plan page, a decisions page and a blocks page with `choice` and `multi` inputs are opened, each with images on some items and no cover marked
- **THEN** each item with images shows its first frame drawn on a canvas, items without images show none, an item with three frames says so, and the cards are still one above the other

### Requirement: The Thumbnail Is the Enlarge Button
The thumbnail SHALL be a button named for the item ("Enlarge mock-up of <name>") and described by the `alt` of the frame it shows. Pressing it SHALL open the full-size view on that item and SHALL NOT pick the option.

#### Scenario: The thumbnail opens, not picks (`thumbnail_click_opens_the_view_without_picking`)
- **WHEN** you click an unpicked option's thumbnail, close the view, then click the same card's text
- **THEN** the first click opens the full-size view and leaves the option unpicked, and the second picks it

### Requirement: Changed Mock-Ups Mark Their Item
A new version that changes which pictures an item's `images` hold, or a frame's `alt` or `label`, SHALL mark that item changed, as any other change to the item does.

#### Scenario: Changed images mark the option (`changed_mockup_marks_its_option_changed`)
- **WHEN** a new version of an options page swaps one option's image for another and leaves the rest
- **THEN** that option's question carries the Changed mark and no other does

### Requirement: Stepping and Frames in the Full-Size View
When the item's question, ask list or block input has other items with images, the view SHALL show Previous and Next and the item's place ("2 of 3"). Left and Right SHALL step to the previous and next item that has images, in page order, without wrapping; keys 1 to 4 SHALL switch to that frame. Each step SHALL announce the item's name and place through a polite live region. On close, focus SHALL return to the thumbnail of the item shown last.

#### Scenario: Step and switch (`full_size_view_steps_options_and_switches_frames`)
- **WHEN** you open the second of three options with images (the first has two frames, a fourth option has none), press Left, press 2, press Right three times, then Escape
- **THEN** the view shows option two, then option one's first frame, then its second frame with that frame's button pressed and its `alt` as the caption, then option two, then option three, and stays on three (the option with no images is skipped), the view's polite live region reads the name and place of each item stepped to, and after Escape the view is closed with focus on option three's thumbnail

## ADDED Requirements

### Requirement: The View Opens on the First Frame
The full-size view SHALL show each item's first frame when it opens on it or steps to it, whichever frame its card shows. Frame buttons and keys 1 to 4 SHALL follow the order the agent listed.

#### Scenario: Opens on the first frame, not the cover (`card_shows_its_cover_and_the_view_opens_on_the_first_frame`)
- **WHEN** an option's and an ask's frames are Before and After with After as the cover, and you press each thumbnail, then 2
- **THEN** each card shows After, the view opens on Before with its button pressed, then shows After, and the buttons read Before, After

### Requirement: A Card Names Its Cover
When an item has several frames and one is the cover, its card SHALL, in place of the count, name the frame shown and its place in the list ("After, 2 of 2"), on one line inside the thumbnail's box, with a long label cut short and the place kept whole. These words SHALL carry `data-ao-ui`. With no cover the count SHALL read as before ("2 frames").

#### Scenario: Described as the cover (`thumbnail_is_described_by_its_cover`)
- **WHEN** a card's frames are Before and After with After as the cover
- **THEN** it reads "After, 2 of 2", and its button's description is After's `alt`, then those words

#### Scenario: Marked as interface text (`mockup_interface_text_is_marked`)
- **WHEN** a card with a cover is drawn
- **THEN** the cover's label and place, seen and read out, carry `data-ao-ui`

#### Scenario: A long label stays in the box (`long_cover_label_is_cut_short_in_the_thumbnail`)
- **WHEN** the cover's label is 40 wide letters, in a window 320 px wide
- **THEN** the words stay on one line inside the thumbnail's box, and "2 of 2" is whole

### Requirement: Frame Order and Cover Are No Change
A new version that changes only the order of an item's frames, or which one is the cover, SHALL NOT mark the item changed and SHALL clear nothing for it: unsent picks, a staged plan verdict and, for an `image` block, the values after it stay. Work kept in the browser from before this rule SHALL stay too, unless the version it is first restored on also has a new order.

#### Scenario: A new order or cover keeps your pick (`new_frame_order_or_cover_keeps_your_pick`)
- **WHEN** you pick an option whose frames are After and Before, and the agent publishes a version that lists them as Before and After with After as the cover
- **THEN** the pick stays, nothing is marked Changed, and the card reads "After, 2 of 2"

#### Scenario: Every kind of item (`frame_order_and_cover_are_no_change`)
- **WHEN** staged work moves to a version that changes only the order or the cover of frames on an option, an ask, a plan question or a block `choice` option, or the order in an `image` block, and then to one that also changes a frame's `alt`, `label` or `asset`
- **THEN** the first clears and marks nothing, and the second marks that item and clears as any change does

#### Scenario: Work from before the rule (`work_saved_before_frame_order_was_ignored_still_carries`)
- **WHEN** work staged before this rule on an item whose frames are Now and Later moves to a version that leaves the item as it was, or only marks Later as the cover, and work staged by an older tab on Before and After, with After the cover, moves to a version that leaves it as it was
- **THEN** every pick stays and no item is marked

#### Scenario: Restored, then a new order (`work_saved_before_frame_order_was_ignored_survives_a_later_order`)
- **WHEN** a page whose frames are Now and Later is opened with work in storage from before this rule, on the same version, and the agent then publishes them as Later and Now
- **THEN** the pick stays and nothing is marked Changed

#### Scenario: The pre-fill (`prefill_keeps_a_pick_across_a_new_frame_order`)
- **WHEN** you answered a version, and the next one changes only the order and cover of the picked question's frames
- **THEN** the new version shows your pick pre-filled
