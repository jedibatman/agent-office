## ADDED Requirements

### Requirement: Page Image Route
`GET /api/pages/{id}/assets/{asset}` SHALL answer 200 with an image's bytes only when the page exists and one of its kept versions uses that image, with `Content-Type` exactly the type found at upload, `Content-Length`, `Cross-Origin-Resource-Policy: same-origin`, and the CSP, security and `Cache-Control: no-store` headers of every `/api` reply. It SHALL change nothing and send no event.

#### Scenario: Serves what the page uses (`page_image_route_serves_images_the_page_uses`)
- **WHEN** a paired browser reads, with the header, an image page A's current version uses, one only A's version 2 of 3 uses, one only page B uses, an unknown id, an id of 63 characters and an image of a page that doesn't exist
- **THEN** the first two are 200 with their bytes, their exact type, `nosniff`, `no-store` and `Cross-Origin-Resource-Policy: same-origin`, the next two and the last 404 `not_found`, and the short id 422 `invalid_data: asset`

### Requirement: Page Image Route Refusals
A page that doesn't exist, or an image its kept versions don't use (another page's, a pruned version's, or none), SHALL get 404 `not_found` alike; an `asset` that isn't 64 lowercase hexadecimal characters SHALL get 422 `invalid_data: asset`. The route SHALL need the cookie and the `X-Agent-Office: 1` header as every `/api` route does. Its logs SHALL hold the route, page id, asset id and code only.

#### Scenario: Behind the browser checks (`page_image_route_needs_cookie_and_header`)
- **WHEN** the route is read with the header but no cookie, and with the cookie but without `X-Agent-Office: 1` (as a plain image element would)
- **THEN** the first gets 401 `unauthorized` and the second 403 `forbidden`, and neither carries image bytes

#### Scenario: Gone with its version (`page_image_route_stops_when_the_version_is_pruned`)
- **WHEN** the only version that used an image is pruned by a publish
- **THEN** the route answers 404 `not_found` for it
