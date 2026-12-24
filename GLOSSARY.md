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
**YNAB plan**: the top-level container for YNAB data; accounts, categories, payees and transactions all belong to a plan (S2-D1, S3-D2).
**YNAB account**: every transaction belongs to an account; an account is either "on budget", where its activity is categorized and planned, or a tracking account, where only its balance is tracked (`on_budget` flag) (S2-D2, S3-D3, S3-D4).
**YNAB categories**: the categories for a plan, organized into category groups; category amounts (assigned, activity, available) are specific to a month (S2-D3, S3-D5).
**Transfer payee**: a special payee that represents transfers between accounts; a payee with `transfer_account_id` set is the transfer payee for that account (S2-D4, S3-D7, S3-D34).
**Payee location**: the GPS coordinates stored, with the user's permission, when a transaction with a payee is entered on the YNAB mobile apps; the Payee Locations resource makes these locations available (S2-D5, S3-D8, S3-D50, S3-D9).
**Plan month**: one month of a YNAB plan, where Ready to Assign, Age of Money and category (assigned / activity / available) amounts are available (S2-D6, S3-D10).
**Money movement**: a record of money moved between two categories, or between a category and Ready to Assign, within a plan month; movements performed together are linked by a money movement group; each movement has a `from_category_id` and a `to_category_id` (S2-D7, S3-D11, S3-D12, S3-D48, S3-D49).
**Split transaction**: a YNAB transaction represented with subtransactions (S2-D8, S3-D14).
**Scheduled transaction**: an upcoming or recurring YNAB transaction that has not yet been entered into an account, with a `frequency` and the dates `date_first` and `date_next`; created with a future date (S2-D9, S3-D15, S3-D16, S3-D18).
**YNAB user**: the currently authenticated user of the YNAB API (S3-D1).
**YNAB payees**: the payees for a plan (S3-D6).
**YNAB transactions**: the transactions for a plan (S3-D13).
**Plan export**: `GET /plans/{plan_id}`, which returns a single plan with all related entities; "effectively a full plan export" (S3-D17).
**Transfer payee id (account)**: the payee id to use when transferring to an account (`AccountBase.transfer_payee_id`) (S3-D19).
**Direct import in error**: `true` when an account linked to a financial institution (`direct_import_linked=true`) has a linked connection that is not in a healthy state (S3-D20).
**Assigned (budgeted)**: the amount assigned to a category in a month, in milliunits (`CategoryBase.budgeted`) (S3-D21).
**Activity (category)**: the activity amount of a category in a month, in milliunits (`CategoryBase.activity`) (S3-D22).
**Available (category balance)**: the available balance of a category in a month, in milliunits (`CategoryBase.balance`) (S3-D23).
**Goal type codes (YNAB)**: `TB` = Target Category Balance, `TBD` = Target Category Balance by Date, `MF` = Monthly Funding, `NEED` = Plan Your Spending; `DEBT` has no stated meaning (S3-D24, S3-D25, S3-D26, S3-D27).
**Set Aside / Refill**: rollover behaviour of a `NEED` goal: with `goal_needs_whole_amount` true the goal always asks for the target amount in the new month ("Set Aside" / "Set aside another..."); with false, previous month funding is used ("Refill" / "Refill up to...") (S3-D28, S3-D29, S3-D39, S3-D40).
**Goal months to budget**: the number of months, including the current month, left in the current goal period (S3-D30).
**Goal under funded**: the funding still needed in the current month to stay on track towards the goal within the current goal period (S3-D31).
**Goal overall funded**: the total amount funded towards the goal within the current goal period (S3-D32).
**Goal overall left**: the funding still needed to complete the goal within the current goal period (S3-D33).
**Payee categorization**: how a payee's transactions get a category: `history` uses the category from the payee's recent transactions, `fixed` always uses the category chosen for the payee, `none` leaves them uncategorized (S3-D35).
**Transfer transaction**: a transaction (or subtransaction, or scheduled transaction) with `transfer_account_id` set to the account it transfers to; `transfer_transaction_id` is the id of the transaction on the other side of the transfer (S3-D36, S3-D37, S3-D41, S3-D42, S3-D43).
**Matched transaction**: the transaction a transaction is matched to, identified by `matched_transaction_id` (S3-D38).
**Income (plan month)**: the total amount of transactions categorized to 'Inflow: Ready to Assign' in the month (S3-D44).
**Budgeted (plan month)**: the total amount assigned (budgeted) in the month (S3-D45).
**Activity (plan month)**: the total amount of transactions in the month, excluding those categorized to 'Inflow: Ready to Assign' (S3-D46).
**Ready to Assign (`to_be_budgeted`)**: the plan month field that holds the available amount for 'Ready to Assign' (S3-D47).
