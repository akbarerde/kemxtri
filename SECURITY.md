# Security Policy

## Supported versions

KEMXTRI has no versioned releases yet. Security fixes are made on the default branch only.

| Version                      | Supported |
| ---------------------------- | --------- |
| Default branch (latest)      | ✅        |
| Older commits, forks, copies | ❌        |

## Reporting a vulnerability

> [!CAUTION]
> **Do not report security vulnerabilities through public GitHub issues, discussions, or pull requests.**

Report vulnerabilities privately through GitHub:

1. Open this repository's **Security** tab.
2. Select **Report a vulnerability**.
3. Fill in the form and submit it.

Only you and the maintainers can see the report.

Please include as much of the following as you can:

- **Type of issue**, e.g. cross-site scripting, authentication bypass, server-side request forgery, or exposed secret.
- **Location:** affected routes, files, or components, and the commit SHA you tested.
- **Steps to reproduce**, including any proof-of-concept code, requests, or screenshots.
- **Impact:** what an attacker could achieve, and under which conditions.
- **Suggested fix**, if you have one.

## What to expect

| Step                    | Target                                     |
| ----------------------- | ------------------------------------------ |
| Acknowledge your report | Within 5 business days                     |
| Initial assessment      | Within 10 business days                    |
| Status updates          | At least every 14 days until resolved      |
| Fix and advisory        | As soon as possible, depending on severity |

We practice coordinated disclosure. Please give us a reasonable amount of time to fix the issue before you share it publicly. With your permission, we will credit you in the published security advisory.

## Scope

**In scope**

- Source code in this repository (`apps/web/main`, `apps/native/console`, `services/core/`, `packages/ui/components`)
- Build and deployment configuration

**Out of scope**

- Vulnerabilities in third-party dependencies that do not affect KEMXTRI. Report those to the upstream project. If an upstream issue does affect KEMXTRI, report it here too.
- Social engineering, phishing, or physical attacks
- Denial-of-service attacks or volumetric testing
- Reports from automated scanners without a demonstrated, exploitable impact
- Missing best-practice headers or settings without a demonstrated, exploitable impact

## Guidelines for researchers

- Test only against your own local instance or accounts you own.
- Do not access, modify, or delete data that belongs to others.
- Do not degrade or disrupt the service for other users.
- Stop testing and report immediately if you encounter sensitive data.

## Security practices for contributors

- Never commit secrets, API keys, or credentials. `.env*` files are ignored by Git; keep them that way.
- Keep dependencies up to date, and apply security updates promptly.
- Validate and sanitize all external input, on the server as well as the client.
