# OAuth Application Requirements (privacy policy, permissions, naming)

Rules an OAuth application must meet to leave Restricted Mode and stay enabled.

Sources: `sources/S1.md`. Line format: item ID, kind, text (verbatim from the source digest).

## Items

- S1-R04 (required): All OAuth Application integrations must abide by the API Terms of Service (#terms) and the OAuth Application Requirements (#oauth-requirements); failure to do so will result in disabling of the application.
- S1-R30 (required): "You must publish a privacy policy that is displayed to users."; "YNAB is not responsible for reviewing your Privacy Policy and determining whether it is compliant with all applicable privacy laws. YNAB is also not responsible for any other policies on your site."
- S1-R50 (required): "There are sites like Terms Feed that can assist with drafting a privacy policy. We do not represent, warrant, or guarantee that the language provided by the Terms Feed privacy policy generator will ensure compliance with data privacy laws. You may consult a lawyer at your own expense if you need guidance."
- S1-R31 (required): The privacy policy must state honestly the purposes for which user data is used (each purpose disclosed), and use of YNAB user data must be limited to the disclosed practices.
- S1-R32 (required): The privacy policy must give an accurate and comprehensive explanation of how data obtained through the YNAB API is handled, stored, secured, and how long it is kept, and how the application accesses, uses, stores, or shares YNAB user data.
- S1-R33 (required): The privacy policy must guarantee that data obtained through the YNAB API will not unknowingly be passed to any third party.
- S1-R34 (required): The privacy policy must give a method for users to delete their data (can be a contact email), and user data must be deleted on request.
- S1-R35 (required): The privacy policy must include a "Last Updated" date.
- S1-R36 (required): If the application accesses a type of data not disclosed in the privacy policy at authorization, or changes how it uses user data, it must update the privacy policy and prompt the user to consent before accessing the data.
- S1-R37 (required): Display the privacy policy URL in the OAuth client configuration when the application is publicly available, and display it prominently in the application interface.
- S1-R38 (required): Request only the minimum necessary permissions and no access to information you don't need; request access in context, via incremental authorization, wherever possible.
- S1-X20 (constraint): "Do not engage in any activity that may deceive, misrepresent, or lead to unauthorized use of YNAB’s API. Do not (1) misrepresent the data you collect or what you use with user data, (2) access, aggregate, or analyze YNAB user data if the data will be sold to a third party, (3) mislead us about your application’s operating environment, (4) use undocumented APIs without express written permission, and (5) make false or misleading statements about any entities that have authorized or managed your application."
- S1-X21 (constraint): The application must not directly request, handle or store any financial account credentials other than an access token obtained directly from a financial institution using OAuth.
- S1-X14 (constraint): You are NEVER ALLOWED to directly request, handle or store credentials associated with users' financial accounts; securely storing an access token obtained directly from a financial institution using OAuth is allowed.
- S1-R39 (required): Maintain a secure operating environment.
- S1-X22 (constraint): The application name and web address (DNS name) must not include "YNAB" or "You Need A Budget" unless preceded by the word "for"; acceptable: "Budget Tools", "Transaction Syncer", "Currency Tools for YNAB"; unacceptable: "YNAB Tools", "YNAB Transaction Syncer", "Advanced YNAB".
- S1-X23 (constraint): Graphics or artwork may not be modifications of official YNAB branding and must be distinguishable from YNAB's graphics or artwork.
- S1-X17 (constraint): An integration or app may not identify or refer to YNAB in any manner that suggests it is sponsored, endorsed, or supported by YNAB, including its name, description, graphics and artwork, and web address (DNS name).
