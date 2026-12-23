## ADDED Requirements

### Requirement: Mock-Ups Draw Under the Strict CSP
The UI SHALL draw page images from bytes it fetched itself, with the `X-Agent-Office: 1` header, without any change to the Strict CSP and without any CSP violation: the bytes are decoded in the page and drawn on a canvas, so no image URL is ever loaded. No UI code SHALL set an image's source attribute or make an object URL for one.

#### Scenario: Bytes drawn on a canvas under the CSP (`bitmap_from_fetched_bytes_draws_under_the_csp`)
- **WHEN** a paired page, in a task of its own, decodes a 4 by 4 PNG held as bytes with `createImageBitmap` and draws it on a canvas, then reads back one pixel
- **THEN** the pixel has the PNG's colour, no `securitypolicyviolation` event fired, and the reply's CSP is exactly Strict CSP's string

#### Scenario: An object URL is refused (`blob_image_url_is_refused_under_the_csp`)
- **WHEN** the same page sets a new image element's source to an object URL of the same PNG
- **THEN** the image fails to load and one `securitypolicyviolation` event names `img-src`, which shows the first scenario's check can see a refusal

#### Scenario: Pages with mock-ups load cleanly (`mockup_pages_report_no_csp_violation`)
- **WHEN** an options page, a decisions page and a blocks page that use images are opened, and a full-size view is opened on each
- **THEN** every thumbnail and full-size image draws, and no `securitypolicyviolation` event fired and no CSP report appears in the console
