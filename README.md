# Company Lookup for Attricat

Type a NIP and the company's name and address fill in. The extension asks
the Polish VAT taxpayer register (*Wykaz podatników VAT*, the "white list")
about a NIP, and the EU's VIES about a VAT number of another member state.

- **In the record form**, when the number changes, it proposes the name,
  street, post code and city, and optionally REGON and KRS. Proposals are
  unsaved changes: nothing is stored until the person saves, and a field
  they typed themselves is never replaced.
- **On a saved record**, the **Fill from register** action (Polish:
  *Uzupełnij z rejestru*) looks the number up again and writes the fields
  that differ, for records that were imported or have gone stale.

It needs no account, API key or configuration. The interface is in English
and Polish and follows each person's language.

## Install

Install **Company Lookup** from **Manage → Extensions → Marketplace**, grant
its permissions, and enable it. To install a build of your own, run
`just pack` and upload `dist/attricat-nip-lookup-<version>.tar.zst` under
**Manage → Extensions → Upload archive**.

| Permission | Why |
| --- | --- |
| `network.request` with `polish-vat-register` | Ask `wykazpodatnikowvat.mf.gov.pl` about a NIP. |
| `network.request` with `vies` | Ask `ec.europa.eu` (VIES) about an EU VAT number. |
| `storage.extension` | Remember each answer for the rest of the day. |
| `attricat.read`, `attricat.write` | The record action reads the record's number and writes the fields. The form assists write nothing. |
| `client.form_assist`, `client.commands` | Propose values in the record form. |
| `client.record_action`, `client.notification`, `client.refresh` | Show the action, report its result and reload the record. |
| `logging.write` | Log a register that fails. |

## Set up a blueprint

The extension works with fixed attribute codes, all `string` fields:

| Attribute | Holds | Filled from |
| --- | --- | --- |
| `nip` | The tax number the person types | (never written) |
| `name` | Company name | both registers |
| `street` | Street and building number | both registers |
| `post_code` | Post code | both registers |
| `city` | City | both registers |
| `regon` | REGON | Polish register |
| `krs` | KRS number | Polish register |

List what the blueprint should use in its detail view:

```yaml
views:
  detail:
    type: stack
    extensions:
      - attricat-nip-lookup/company
      - attricat-nip-lookup/registry-numbers
      - attricat-nip-lookup/fill-from-register
attributes:
  - {code: nip, value_type: string}
  - {code: name, value_type: string}
  - {code: street, value_type: string}
  - {code: post_code, value_type: string}
  - {code: city, value_type: string}
  - {code: regon, value_type: string}
  - {code: krs, value_type: string}
```

| Entry | Does | The blueprint must have |
| --- | --- | --- |
| `company` | Proposes `name`, `street`, `post_code` and `city` in the form | `nip` and all four fields |
| `registry-numbers` | Proposes `regon` and `krs` in the form | `nip` and both fields |
| `fill-from-register` | Adds the record action | `nip` and at least one of the six fields |

Attricat refuses to save a blueprint that lists an assist without every
field it proposes, so leave out `registry-numbers` when the blueprint has no
`regon` and `krs`. The action fills whichever of the six fields exist.

## Numbers

- A number without a country prefix is a NIP. Spaces, hyphens and dots are
  ignored: `774-000-14-54`, `7740001454` and `PL 7740001454` are the same.
- A NIP is looked up once it has ten digits and a valid check digit, so
  typing costs no requests and a typo is not sent anywhere.
- A number with another member state's prefix (`DE…`, `IE…`, `EL…` for
  Greece, `XI…` for Northern Ireland) goes to VIES.

Under the proposed name the form shows where it came from, with the
taxpayer's VAT status for a NIP: *Polish VAT register, status: Czynny*.

## What the registers know

- **The Polish register lists VAT taxpayers only**: active, exempt, and
  those removed or refused within the last five years. A company that never
  registered for VAT is not found.
- A company gets its registered office; a sole trader, who has none in the
  register, gets the place of business.
- **VIES gives one address text**, formatted differently by each country,
  and some countries (Germany and Spain among them) publish neither name
  nor address. The extension splits a multi-line address into street, post
  code and city as well as it can, and puts a one-line address in `street`.
  Check what it proposes for foreign companies.
- Names arrive as the registers hold them, usually in capitals.

## Limits

The Polish register accepts **100 requests a day**. The extension keeps to
that budget itself, and remembers every answer, including "not found", until
the date changes (UTC), so asking about the same number again costs nothing.
When the budget is spent, the form proposes nothing and the action says so.

A register that is slow or down never blocks the form: after a few seconds
the form simply stays as it is.

## Privacy

Only the tax number leaves Attricat, to the register it belongs to. The
extension logs failures without the number, because a sole trader's NIP is
personal data.

## Development

```sh
just check        # fmt, clippy, unit tests
just pack         # dist/attricat-nip-lookup-<version>.tar.zst
```

`server/lookup-core` holds the rules (number checks, register answers,
address splitting, texts) and their unit tests; `server/component` is the
WebAssembly component on `attricat:host@1.2.0`.

The end-to-end scenario side-loads the archive into a running Attricat
worktree stack and asks the real registers, so the API must reach the
internet. It must print `All checks passed`:

```sh
ATTRICAT_WORKTREE=<attricat checkout> just e2e
```

It asks the Polish register about three numbers and VIES about one. The
answers are remembered for the day, so further runs that day use none of
the daily budget. It checks:

- both assists offered for a blueprint that lists them
- name, street, post code and city proposed from a NIP, with the source note
- REGON and KRS proposed by the second assist
- a field the person edited, and one already right, left alone
- an unfinished, a mistyped and an unknown NIP proposing nothing
- an EU VAT number answered by VIES
- the action filling a saved record and replacing a stale value
- a second run changing nothing, answered in Polish
- a record without a number, with a mistyped one and with an unknown one
  getting a warning and no write

## License

MIT
