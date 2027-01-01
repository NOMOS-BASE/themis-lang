# Security policy

## Supported versions

| Version | Supported |
|---|---|
| 0.1.0 | Best effort |
| 0.2.0 (V1.1) | When released, best effort |

The release set 0.1.0 ships the specification set, the compiler workspace and the standard library. Security reports about the specifications, the compiler, the host runtime, the standard library, the documentation or the repository itself are welcome.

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

- The maintainers acknowledge a private report within 3 working days and give an initial assessment within 10 working days. The disclosure timeline is agreed with the reporter; no fixed public disclosure date is promised.
- The maintainers review a report and confirm or reject the finding.
- The maintainers credit the reporter in the release notes unless the reporter asks to stay anonymous.

## Scope

This policy covers the repository contents: specifications under `spec/`, documentation files at the repository root, and future tooling. Third-party dependencies and external services are out of scope.
