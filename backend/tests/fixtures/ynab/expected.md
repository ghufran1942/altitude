# Expected Altitude state (R-113)

`sync_e2e.rs` reads this list; it is the only source of the values that it compares.
One `##` section per state, one `###` table per kind of row. Row order has no meaning.
Amounts are in cents. `-` is no value. An id shows as the name of its row.

## After the replace of `plan_full.json`

### Report

| transactions.splits_skipped | balance_differences |
| --- | --- |
| 2 | 0 |

### Accounts

| name | kind | on_budget | archived | sort_order |
| --- | --- | --- | --- | --- |
| Checking | checking | yes | no | 0 |
| Savings | savings | yes | no | 1 |
| Visa | credit | yes | no | 2 |
| Brokerage | savings | no | no | 3 |

### Groups

| name | archived | sort_order |
| --- | --- | --- |
| Credit Card Payments | no | 1 |
| Home | no | 2 |
| Fun | no | 3 |

### Envelopes

| name | group | kind | linked_account | archived | sort_order |
| --- | --- | --- | --- | --- | --- |
| Visa | Credit Card Payments | payment | Visa | no | 1 |
| Rent | Home | normal | - | no | 2 |
| Groceries | Home | normal | - | no | 3 |
| Investing | Fun | normal | - | no | 4 |

### Transactions

| date | account | amount_cents | kind | payee | envelope | transfer_account | note | cleared |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-01-01 | Checking | 100000 | starting | Starting Balance | - | - | - | yes |
| 2026-02-01 | Checking | 200000 | normal | Employer | - | - | - | yes |
| 2026-03-02 | Visa | -4500 | normal | Grocer | Groceries | - | - | yes |
| 2026-03-03 | Checking | -20000 | transfer | Transfer : Savings | - | Savings | - | yes |
| 2026-03-05 | Checking | -15000 | normal | Market | - | - | - | yes |
| 2026-03-10 | Checking | -30000 | transfer | Transfer : Brokerage | Investing | Brokerage | - | yes |

### Split parts

`date` and `account` name the transaction of the part.

| date | account | sort_order | amount_cents | payee | envelope | transfer_account | note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-03-05 | Checking | 0 | -6000 | Grocer | Groceries | - | - |
| 2026-03-05 | Checking | 1 | -5000 | - | Rent | - | March share |
| 2026-03-05 | Checking | 2 | -4000 | Transfer : Visa | - | Visa | - |

### Allocations

| month | envelope | amount_cents |
| --- | --- | --- |
| 2026-02 | Rent | 150000 |
| 2026-02 | Groceries | 40000 |
| 2026-03 | Visa | 4500 |
| 2026-03 | Rent | 150000 |
| 2026-03 | Groceries | 45000 |
| 2026-03 | Investing | 30000 |

### Monthly totals

| month | envelope | total_cents |
| --- | --- | --- |
| 2026-02 | - | 200000 |
| 2026-03 | Rent | -5000 |
| 2026-03 | Groceries | -10500 |

### Account totals

| account | total_cents |
| --- | --- |
| Checking | 235000 |
| Savings | 20000 |
| Visa | -500 |
| Brokerage | 30000 |

## After the delta of `plan_delta.json`

The delta leaves out the account `Visa`, so its balance is not compared.

### Report

| accounts.upserted | accounts.archived | categories.groups_archived | categories.envelopes_upserted | categories.envelopes_archived | months.allocations_upserted | transactions.transfer_counterparts | transactions.splits_upserted | transactions.splits_deleted | transactions.splits_skipped | transactions.split_sum_mismatches | balance_differences |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 3 | 1 | 1 | 2 | 1 | 1 | 2 | 3 | 1 | 0 | 0 | 0 |

### Accounts

| name | kind | on_budget | archived | sort_order |
| --- | --- | --- | --- | --- |
| Checking | checking | yes | no | 0 |
| Savings | savings | yes | no | 1 |
| Visa | credit | yes | no | 2 |
| Brokerage | savings | no | yes | 3 |

### Groups

| name | archived | sort_order |
| --- | --- | --- |
| Credit Card Payments | no | 1 |
| Home | no | 2 |
| Fun | yes | 3 |

### Envelopes

| name | group | kind | linked_account | archived | sort_order |
| --- | --- | --- | --- | --- | --- |
| Visa Card | Credit Card Payments | payment | Visa | no | 1 |
| Rent | Home | normal | - | no | 2 |
| Groceries | Home | normal | - | no | 3 |
| Investing | Fun | normal | - | yes | 4 |

### Transactions

| date | account | amount_cents | kind | payee | envelope | transfer_account | note | cleared |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-01-01 | Checking | 100000 | starting | Starting Balance | - | - | - | yes |
| 2026-02-01 | Checking | 200000 | normal | Employer | - | - | - | yes |
| 2026-03-02 | Visa | -4500 | normal | Green Grocer | Groceries | - | - | yes |
| 2026-03-03 | Checking | -20000 | normal | Market | - | - | - | yes |
| 2026-03-05 | Checking | -15000 | normal | Market | - | - | - | yes |
| 2026-03-10 | Checking | -30000 | transfer | Transfer : Brokerage | Investing | Brokerage | - | yes |

### Split parts

| date | account | sort_order | amount_cents | payee | envelope | transfer_account | note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-03-03 | Checking | 0 | -15000 | Transfer : Savings | - | Savings | - |
| 2026-03-03 | Checking | 1 | -5000 | - | Groceries | - | - |
| 2026-03-05 | Checking | 0 | -6000 | Green Grocer | Groceries | - | - |
| 2026-03-05 | Checking | 2 | -9000 | Transfer : Visa | - | Visa | - |

### Allocations

| month | envelope | amount_cents |
| --- | --- | --- |
| 2026-02 | Rent | 150000 |
| 2026-02 | Groceries | 40000 |
| 2026-03 | Visa Card | 4500 |
| 2026-03 | Rent | 150000 |
| 2026-03 | Groceries | 50000 |
| 2026-03 | Investing | 30000 |

### Monthly totals

| month | envelope | total_cents |
| --- | --- | --- |
| 2026-02 | - | 200000 |
| 2026-03 | Groceries | -15500 |

### Account totals

| account | total_cents |
| --- | --- |
| Checking | 235000 |
| Savings | 15000 |
| Visa | 4500 |
| Brokerage | 30000 |
