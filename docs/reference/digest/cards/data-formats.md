# Data formats: milliunits, formatted amounts, dates, timezone

Amount and date conversion.

Sources: `sources/S1.md`, `sources/S2.md`, `sources/S3.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K8: no conversion formula in the sources; S1-F02 is derived. Rounding for currencies with other than 2 decimals is undefined.
- K24: S3 uses "milliunits format" without a definition; the definition is S1-D12 and S1-F02.

## Items

- S1-D12 (definition): Milliunits: the format of currency amounts returned by the API (account balance, category balance, transaction amounts): the number of thousandths of a unit of the currency.
- S1-F02 (formula): Source: "1,000 milliunits equals "one" unit of a currency (one Dollar, one Euro, one Pound, etc.)". Derived (not written as a formula in the source): amount = milliunits / 1000; amount = value in currency units; milliunits = amount in milliunits returned by the API.
- S1-C12 (constant): USD ($): milliunits `123930` = amount `$123.93`.
- S1-C13 (constant): USD ($): milliunits `-220` = amount `-$0.22`.
- S1-C14 (constant): Euro (€): milliunits `4924340` = amount `€4.924,34`.
- S1-C15 (constant): Euro (€): milliunits `-2990` = amount `-€2,99`.
- S1-C16 (constant): Jordanian dinar: milliunits `-395032` = amount `-395.032`.
- S2-C3 (constant): Transaction amounts are specified in milliunits format.
- S2-C5 (constant): `amount`: "The transaction amount in milliunits format."
- S2-I26 (interface): `goal_target`: `Type: integer | null`, `Format: int64`; "The goal target amount in milliunits format."
- S1-I35 (interface): Since v1.82, responses include `..._formatted` and `..._currency` fields with currency formatted amounts; milliunit amounts are still returned for backwards compatibility.
- S1-I70 (interface): Account, category, transaction, scheduled transaction, month and money movement responses include `..._formatted` (amount formatted in the plan's currency format, e.g. "$1,234.56") and `..._currency` (decimal currency value, e.g. 1234.56) fields.
- S2-I9 (interface): `currency_format` fields: `iso_code` (string), `example_format` (string), `decimal_digits` (1), `decimal_separator` (string), `symbol_first` (true), `group_separator` (string), `currency_symbol` (string), `display_symbol` (true)
- S2-I10 (interface): `date_format` fields: `format` (string)
- S1-I36 (interface): All dates returned use ISO 8601 (RFC 3339 "full-date") format, e.g. December 30, 2015 = `2015-12-30`.
- S1-C17 (constant): All dates use UTC as the timezone.
- S2-I27 (interface): `goal_target_date`: `Type: string | null`, `Format: date`; "The goal target date in ISO format (e.g. 2016-12-01)."
- S2-I59 (interface): `date`: "The transaction date in ISO format (e.g. 2016-12-01)."
- S2-I50 (interface): Query `since_date`: `Type: string`, `Format: date`; "If specified, only transactions on or after this date will be included. The date should be ISO formatted (e.g. 2016-12-30)."
- S1-I66 (interface): Scope: the single plan response (`GET /plans/{plan_id}`) named in item 1. "In the same response, a category's goal_snoozed_at is now returned in the same format as the category endpoints, with millisecond precision and a UTC Z suffix (for example 2026-10-05T08:00:00.120Z)."

## Items from S3 (OpenAPI specification `api-1.json`)

- S3-I64 (interface): Schema `DateFormat`: `{"type": ["object", "null"]}`; required `["format"]`; properties: format; description "The date format setting for the plan.  In some cases the format will not be available and will be specified as null."
- S3-R21 (required): `DateFormat` (`type: ["object", "null"]`): "In some cases the format will not be available and will be specified as null."
- S3-I65 (interface): `DateFormat.format`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I66 (interface): Schema `CurrencyFormat`: `{"type": ["object", "null"]}`; required `["currency_symbol", "decimal_digits", "decimal_separator", "display_symbol", "example_format", "group_separator", "iso_code", "symbol_first"]`; properties: iso_code, example_format, decimal_digits, decimal_separator, symbol_first, group_separator, currency_symbol, display_symbol; description "The currency format setting for the plan.  In some cases the format will not be available and will be specified as null."
- S3-R22 (required): `CurrencyFormat` (`type: ["object", "null"]`): "In some cases the format will not be available and will be specified as null."
- S3-I67 (interface): `CurrencyFormat.iso_code`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I68 (interface): `CurrencyFormat.example_format`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I69 (interface): `CurrencyFormat.decimal_digits`: `{"type": "integer", "format": "int32"}`; required: yes; nullable: no; description: none
- S3-I70 (interface): `CurrencyFormat.decimal_separator`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I71 (interface): `CurrencyFormat.symbol_first`: `{"type": "boolean"}`; required: yes; nullable: no; description: none
- S3-I72 (interface): `CurrencyFormat.group_separator`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I73 (interface): `CurrencyFormat.currency_symbol`: `{"type": "string"}`; required: yes; nullable: no; description: none
- S3-I74 (interface): `CurrencyFormat.display_symbol`: `{"type": "boolean"}`; required: yes; nullable: no; description: none
