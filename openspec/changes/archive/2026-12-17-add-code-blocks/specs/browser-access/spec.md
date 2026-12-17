## MODIFIED Requirements

### Requirement: Strict CSP
Every TCP response SHALL carry exactly this `Content-Security-Policy`: `default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; font-src 'self'; connect-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types dompurify vue`.

#### Scenario: CSP on the shell (`csp_header_is_exact_on_the_shell`)
- **WHEN** the browser loads `/`
- **THEN** the reply's `Content-Security-Policy` is exactly the string above

## ADDED Requirements

### Requirement: WebAssembly Without Eval
Under the CSP, the UI SHALL be able to compile its own bundled WebAssembly, while JavaScript `eval` and `new Function` SHALL still be refused, and loading the app, the highlighter included, SHALL report no CSP violation.

#### Scenario: WebAssembly compiles, eval does not (`wasm_compiles_and_eval_stays_blocked_under_the_csp`)
- **WHEN** a paired page compiles a minimal WebAssembly module, then calls `eval('1')` and `new Function('return 1')`
- **THEN** the module compiles, and both calls throw an `EvalError`

#### Scenario: The highlighter loads cleanly (`app_load_reports_no_csp_violation_with_the_highlighter`)
- **WHEN** the app is opened and left until the root element's `data-ao-highlighter` reads `ready`
- **THEN** it reads `ready`, not `failed`, no `securitypolicyviolation` event fired and no CSP report appears in the console
