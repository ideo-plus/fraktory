# Security Policy

## Reporting a vulnerability

Report vulnerabilities privately through GitHub Private Vulnerability Reporting. Open the **Security** tab of this repository and select **Report a vulnerability**, or go to <https://github.com/ideo-plus/fraktory/security/advisories/new>.

This is the only reporting channel. Do not write about a vulnerability in a public issue, pull request, or discussion.

## Supported versions

Only the latest commit on the `main` branch is supported. All crates in this repository set `publish = false`, so there are no released versions yet. When versions are released, a table of the supported versions will be added here.

## What to include in a report

- The affected crate, its version or commit, and the features you enabled.
- The steps to reproduce the problem, or a minimal code sample.
- The impact, such as a memory safety violation, a stop caused by a panic, or unsoundness in `unsafe` code.

## Response

fraktory is maintained by an individual, so responses are best effort. The maintainer aims to acknowledge a report within 7 days.

## Disclosure

fraktory follows coordinated disclosure. Please keep the vulnerability private until a fix is released. The target is a fix within 90 days of your report. After the fix, the maintainer publishes a GitHub Security Advisory. After the crates are published on crates.io, the maintainer also reports each advisory to the RustSec Advisory Database. If you want credit, your name goes in the advisory.

## Out of scope

- Incorrect use of fraktory in an application.
- `unsafe` code in an application that uses fraktory.
- A vulnerability that exists only in a dependency. Report it to the upstream project.
- A stop caused by an intended resource limit.

## Bug bounty

There is no bug bounty program.
