# Code signing policy

Windows releases are not code-signed yet. The project plans to apply for free open-source
code signing again once it is better established. Until then, check downloads against the
`SHA256SUMS.txt` file published with every release.

## What gets signed

When signing starts: only `steam-update-all.exe` from this repository's GitHub releases.
Every release is built by GitHub Actions (`.github/workflows/release.yml`) from the tagged
source in this repository, after all tests and quality checks pass. Nothing is built or
signed by hand.

## Team roles

This is a one-person project. I, the maintainer, [tarus13](https://github.com/tarus13), am:

- **Committer and reviewer:** writes and reviews every change.
- **Approver:** approves each signing request before a release is signed.

The maintainer uses multi-factor authentication on GitHub.

## Privacy

This program does not send any information to other computers. It connects only to the
Steam client on the same computer (127.0.0.1), and only to show the Update All button and
start the updates you ask for. It collects nothing and has no telemetry.
