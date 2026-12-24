# MCP server, client libraries, integrations

Official MCP server and tools; official and community libraries.

Sources: `sources/S1.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items

- S1-I88 (interface): "To connect YNAB to a supported AI assistant, follow the setup guide." Setup guide link: https://support.ynab.com/en_us/mcp-S1wvNaXAMe
- S1-I41 (interface): Official YNAB MCP server: Server URL `https://api.ynab.com/mcp`; supported clients: Claude (including Claude Code), ChatGPT (including Codex), and Gemini (including Antigravity); lets AI assistants read and update one or more YNAB plans.
- S1-R22 (required): When connecting, the user logs in, picks a default plan and chooses read-only or read and write access; tools use the default plan unless the user asks about another plan they own; a read-only connection gets only the read tools.
- S1-R23 (required): For YNAB Together users, a connection includes plans they own and share with the group but not plans others share with them; changes apply to the shared plan for every member; YNAB emails members who can see the user's plans when a connection is made.
- S1-R47 (required): "To connect different plans, transfer plan ownership."
- S1-C19 (constant): Each MCP connection is subject to the same rate limit as the API.
- S1-I42 (interface): `list_plans` (Read): lists the plans the user owns.
- S1-I43 (interface): `list_accounts` (Read): lists accounts with their type, balance, and note.
- S1-I44 (interface): `list_current_month` (Read): lists every category for the current month with assigned, activity, available, targets, and notes, plus Ready to Assign.
- S1-I45 (interface): `list_category_details` (Read): lists monthly history for one or more categories.
- S1-I46 (interface): `list_months` (Read): lists income, total assigned, and total activity for each month in a range.
- S1-I47 (interface): `list_transactions` (Read): lists transactions, filtered by date, account, category, payee, or status.
- S1-I48 (interface): `list_scheduled_transactions` (Read): lists scheduled transactions.
- S1-I49 (interface): `search_payees` (Read): finds payees by name.
- S1-I50 (interface): `list_payee_activity` (Read): lists payees with their transaction count, total, and latest date over a date range.
- S1-I51 (interface): `update_month_categories` (Write): changes the current month's assigned amounts and snoozes or unsnoozes targets.
- S1-I52 (interface): `create_category` (Write): creates a category in a category group.
- S1-I53 (interface): `update_categories` (Write): changes the name, note, group, target, or hidden state of one or more categories.
- S1-I54 (interface): `update_category_group` (Write): changes a category group.
- S1-I55 (interface): `create_transaction` (Write): creates a transaction.
- S1-I56 (interface): `update_transactions` (Write): changes one or more transactions, such as recategorizing or approving a batch.
- S1-I57 (interface): `create_scheduled_transaction` (Write): creates a scheduled transaction.
- S1-I58 (interface): `update_scheduled_transaction` (Write): changes a scheduled transaction.
- S1-I59 (interface): Official JavaScript library: npm package `ynab` (`npm install ynab`), source https://github.com/ynab/ynab-sdk-js, usable server-side (Node.js) or in the browser; usage `const ynabAPI = new ynab.API(accessToken); const plansResponse = await ynabAPI.plans.getPlans(); const plans = plansResponse.data.plans;`.
- S1-I60 (interface): Official Ruby library: gem `ynab` (`gem install ynab`, or `gem 'ynab'` in a Gemfile), source https://github.com/ynab/ynab-sdk-ruby; usage `ynab_api = YNAB::API.new(access_token); plans_response = ynab_api.plan.get_plans; plans = plans_response.data.plans`.
- S1-I61 (interface): Official Python library: PyPI `ynab` (`pip install ynab`), source https://github.com/ynab/ynab-sdk-python; usage `configuration = ynab.Configuration(access_token = "...")`, `with ynab.ApiClient(configuration) as api_client: plans_api = ynab.PlansApi(api_client); plans_response = plans_api.get_plans(); plans = plans_response.data.plans`.
- S1-I62 (interface): Community libraries (not supported by YNAB): .NET YNAB.API.Client (github.com/tombly/ynab-api-client); Elixir ynab-elixir (github.com/teedang19/ynab-elixir); Go ynab-go (github.com/kevinburke/ynab-go); Java "Java SDK for YNAB API" (github.com/daviddietz/ynab-sdk); Julia ynab-tools (github.com/tonyrubak/ynab-tools); Kotlin ynab-kmp-api (github.com/libec/ynab-kmp-api); Perl WWW::YNAB (metacpan.org/pod/WWW::YNAB); PHP ynab-sdk-php (github.com/JPry/ynab-sdk-php); PowerShell Posh-YNAB (github.com/ConnorGriffin/Posh-YNAB); R rnab (github.com/ejkreboot/rnab); Rust rust-ynab (github.com/smythg4/rust-ynab); Swift swiftynab (github.com/andrebocchini/swiftynab).
- S1-X10 (constraint): Community libraries are not affiliated with YNAB; YNAB is not responsible and cannot be held liable for potential data breaches from their use; by adding them you assume any associated risks.
- S1-R48 (required): Community libraries: "Please review their respective privacy policies, as they may differ from ours."
- S1-D13 (definition): Official YNAB integrations: YNAB MCP Server, API Starter Kit (https://github.com/ynab/ynab-api-starter-kit, implements the Implicit Grant Flow per #oauth-applications), Zapier for YNAB.
- S1-D14 (definition): Third Party: applications developed by the YNAB community, not supported by YNAB (65 listed, e.g. "BankSync", "Calendar for YNAB", "Sync for YNAB"); OAuth application builders can request to be listed.
- S1-X04 (constraint): MCP servers and other integrations that connect AI assistants such as ChatGPT or Claude to YNAB user data will not be approved as OAuth applications; YNAB may also decline applications that send YNAB user data to third-party AI models.
- S1-X05 (constraint): YNAB does not remove Restricted Mode for MCP servers or other integrations that connect AI assistants such as ChatGPT or Claude to YNAB user data.
