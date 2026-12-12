# Agent instructions

## Host ABI

The extension targets the additive `attricat:host@1.2.0` ABI (`host_api`
`>=1.2.0, <2.0.0`; WIT vendored in `server/component/wit`) and the
`outcome-extension` world. `server/component/wit/attricat-extension.wit` is the
[attricat-extension-sdk](https://github.com/attricat/attricat-extension-sdk)
`wit/attricat-host-1.2.0.wit` verbatim; never copy the core repository's
unreleased `wit-host/`, and never edit the vendored file by hand.
`just build-server` fails if the component imports anything other than
`attricat:host@1.2.0`.

## Layout

- `server/lookup-core`: host-independent rules (tax numbers, register
  answers, address splitting, texts). Unit-test new rules here.
- `server/component`: the WASM component. `lookup.rs` is the only place that
  calls a register, and it remembers every answer for the day.

## Rules

- The attribute codes in `lookup-core/src/company.rs` and the form assists'
  `watch` and `proposes` in `manifest.json` must agree; a form assist's codes
  are fixed by the manifest.
- The Polish register allows 100 requests a day. Never ask it about a number
  that fails `TaxNumber::parse`, and never bypass the cache.
- Do not log tax numbers.
- Every text a person sees exists in English and Polish in
  `lookup-core/src/texts.rs`.

## Verification

Unit tests are not enough. Run `just check` and `just pack`, then
`ATTRICAT_WORKTREE=<attricat checkout> just e2e` against a running Attricat
worktree stack; it must print `All checks passed`. Extend `e2e/verify.mjs`
with every behaviour you add. Use only large public companies' numbers there,
and assert on the shape of what the registers answer, not on its content.

## No customer specifics

Never store anything specific to a customer here: names, data, tax numbers or
business rules.
