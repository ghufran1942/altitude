# Glossary

Domain terms. Terms from the reference digest cite their item ID (`docs/reference/digest/sources/`). YNAB terms have the prefix "YNAB" where Altitude may use the same word for its own concept.

**YNAB API**: the YNAB REST API; it uses the JSON data format and is secured with HTTPS (S1-D01).
**YNAB API v1**: the current API version, mostly read-only: `GET` requests, with some `POST`, `PATCH` and `DELETE` requests on several resources (S1-D10).
**Access token (YNAB)**: the credential sent on every YNAB API request; tied directly to a YNAB account but can be independently revoked; obtained as a Personal Access Token or through an OAuth Application (S1-D11, S1-D02).
**Personal Access Token**: an access token created by an account owner and intended to be used only by that same account owner, without a full OAuth authentication flow (S1-D03).
**OAuth**: a secure way for a third-party application to obtain delegated but limited permissions to a user account (S1-D04).
**Restricted Mode**: the state a newly created YNAB OAuth application is placed in initially (S1-D05).
**OAuth grant types (YNAB)**: the YNAB API supports two OAuth grant types, Implicit Grant and Authorization Code Grant (S1-D06).
**Implicit Grant**: the "client-side flow"; the grant type for scenarios where the application Secret cannot be kept private, such as a browser or a mobile app (S1-D07).
**Authorization Code Grant**: the "server-side flow"; the grant type for server-side applications, private and under the developer's control, where the application Secret can be protected (S1-D08).
**PKCE**: Proof Key for Code Exchange (RFC 7636); protects the authorization code from interception by ensuring that the client exchanging the code is the same client that initiated the authorization request (S1-D09).
**Milliunits**: the format of YNAB currency amounts: the number of thousandths of a unit of the currency (S1-D12).
**Official YNAB integrations**: YNAB MCP Server, API Starter Kit, Zapier for YNAB (S1-D13).
**Third Party (YNAB integrations)**: applications developed by the YNAB community, not supported by YNAB (S1-D14).
**YNAB plan**: the top-level container for YNAB data; accounts, categories, payees and transactions all belong to a plan (S2-D1).
**YNAB account**: every transaction belongs to an account; an account is either "on budget", where its activity is categorized and planned, or a tracking account, where only its balance is tracked (`on_budget` flag) (S2-D2).
**YNAB categories**: the categories for a plan, organized into category groups; category amounts (assigned, activity, available) are specific to a month (S2-D3).
**Transfer payee**: a special payee that represents transfers between accounts; a payee with `transfer_account_id` set is the transfer payee for that account (S2-D4).
**Payee location**: the GPS coordinates stored, with the user's permission, when a transaction with a payee is entered on the YNAB mobile apps (S2-D5).
**Plan month**: one month of a YNAB plan, where Ready to Assign, Age of Money and category (assigned / activity / available) amounts are available (S2-D6).
**Money movement**: a record of money moved between two categories, or between a category and Ready to Assign, within a plan month; movements performed together are linked by a money movement group (S2-D7).
**Split transaction**: a YNAB transaction represented with subtransactions (S2-D8).
**Scheduled transaction**: an upcoming or recurring YNAB transaction that has not yet been entered into an account, with a `frequency` and the dates `date_first` and `date_next` (S2-D9).
