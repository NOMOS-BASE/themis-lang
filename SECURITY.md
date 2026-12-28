# Security policy

## Supported versions

| Version | Supported |
|---|---|
| 0.0.1 | Best effort |

Version 0.0.1 of Themis Lang is a specification set. No compiler, runtime or implementation exists yet, so there is no runnable product to patch. Security reports about the specifications, the documentation or the repository itself are still welcome.

## Reporting a vulnerability

Report a vulnerable specification rule, an unsafe default or any other security concern in private.

1. Use GitHub private vulnerability reporting on the repository's **Security** tab. This keeps the report visible only to the maintainers.
2. If GitHub private vulnerability reporting is unavailable, contact the maintainers through GitHub and ask for a private channel before you share details.
3. For non-sensitive findings, such as a documentation defect or a typo, open a regular GitHub issue.

Include the following in a report:

- The affected document, section and path.
- A description of the weakness and the attack or failure scenario it enables.
- Suggested mitigation, if you have one.

Do not include sensitive details, exploit code or personal data in a public GitHub issue.

## What to expect

- The maintainers review a report and confirm or reject the finding.
- The maintainers credit the reporter in the release notes unless the reporter asks to stay anonymous.
- Response times and a disclosure timeline are OPEN and are recorded by the project owner.

## Scope

This policy covers the repository contents: specifications under `spec/`, documentation files at the repository root, and future tooling. Third-party dependencies and external services are out of scope.
