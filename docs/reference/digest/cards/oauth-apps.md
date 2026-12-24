# OAuth applications: registration, Restricted Mode, rules

Creating and running an OAuth application for other users.

Sources: `sources/S1.md`. Line format: item ID, kind, text (verbatim from the source digest).

Open entries in `conflicts.md`:

- K7: S1-I86 says "budget" where S1-R10 says "plan".

## Items

- S1-D04 (definition): OAuth: a secure way for a third-party application to obtain delegated but limited permissions to a user account.
- S1-X03 (constraint): For an application that other users use, OAuth is the only option for obtaining access tokens for other users.
- S1-R04 (required): All OAuth Application integrations must abide by the API Terms of Service (#terms) and the OAuth Application Requirements (#oauth-requirements); failure to do so will result in disabling of the application.
- S1-X04 (constraint): MCP servers and other integrations that connect AI assistants such as ChatGPT or Claude to YNAB user data will not be approved as OAuth applications; YNAB may also decline applications that send YNAB user data to third-party AI models.
- S1-D05 (definition): Restricted Mode: the state a newly created OAuth application is placed in initially ("This application is in Restricted Mode.").
- S1-C03 (constant): In Restricted Mode an application is limited to obtaining 25 access tokens for users other than the OAuth application owner; once this limit is reached, new authorizations are prohibited and a message is placed on the Authorization screen.
- S1-R05 (required): To have Restricted Mode removed, request a review via the form (https://form.asana.com/?k=waDWze4QA7flvIE_tCc27w&d=63941951019692); the application must abide by the API Terms of Service and the OAuth Application Requirements; YNAB sends an email confirmation on removal.
- S1-C04 (constant): Restricted Mode review "process takes 2-4 weeks".
- S1-X05 (constraint): YNAB does not remove Restricted Mode for MCP servers or other integrations that connect AI assistants such as ChatGPT or Claude to YNAB user data.
- S1-R06 (required): To create an OAuth Application: sign in, go to "Account Settings" > "Developer Settings", click "New Application" under OAuth Applications, enter the details and save; the saved application shows its Client ID and Client Secret.
- S1-I02 (interface): New OAuth Application form fields: Name; Description ("This will be displayed to users when your application is requesting authorization."); Website URL ("This is the main website URL where users can go to start using it."); Privacy Policy URL ("Requirements for a Privacy Policy are listed here."); Redirect URI(s) ("Use one line per URI"); checkbox "Enable default plan selection when users authorize this application."; checkbox "I acknowledge and confirm this application complies with the API Terms of Service."; buttons Back, Save Application.
- S1-C05 (constant): Redirect URIs for local tests: "For local tests use urn:ietf:wg:oauth:2.0:oob or http://localhost[:port]"; example list: `urn:ietf:wg:oauth:2.0:oob`, `http://localhost`, `http://127.0.0.1`, `https://quantumspending.com`.
- S1-I03 (interface): OAuth Application page shows: Restricted Mode banner, name and description, "Destroy" button, Client ID, Client Secret with "Reset Secret" button, Redirect URI(s) each with a "New Authorization" link, buttons Back and Edit.
- S1-R10 (required): An OAuth application can optionally enable 'default plan selection'; when enabled, the user is asked to select a default plan when authorizing ("This application needs to know which plan to use by default.").
- S1-I86 (interface): Authorization screen text: "This application needs to know which budget to use by default. Please specify it below." (fig oauth-default-plan-selection.png has "plan" in place of "budget").
- S1-I18 (interface): With default plan selection, the value `default` can be passed in lieu of a `plan_id`, e.g. `https://api.ynab.com/v1/plans/default/accounts`.
- S1-I06 (interface): Authorization screen ("Authorize <app name>") shows: app description; Account email with "Log Out"; Requested Permissions "Read: Plans, Accounts, Categories, Payees, Payee Locations, Months, Transactions" and "Write: Create and update transactions, assign to categories"; Plan selector when default plan selection is enabled; statement "This application will not be given access to your email address or any other identifying information and you may revoke access at any time from the Account Settings page."; privacy policy URL; Security Notice; "Authorize" button.
- S1-X07 (constraint): Security Notice: "DO NOT EVER provide financial account credentials (such as your bank username and/or password) directly to the application named "Quantum Spending""; an application that connects to a financial account should redirect the user to the financial institution's secure website (OAuth).
- S1-R46 (required): "Before authorizing, please review our Security Policy and YNAB Terms of Service."
