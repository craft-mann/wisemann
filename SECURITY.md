# Security policy

WiseMann is a local app for confidential documents, so security and privacy reports are taken seriously.

## Supported versions

Only the latest release gets fixes. WiseMann has no auto-update: download the new DMG from the
[Releases page](https://github.com/craft-mann/wisemann/releases).

## Reporting a vulnerability

**Please do not open a public issue for a vulnerability.** Report it privately:

1. Open the repository's **Security** tab and choose **Report a vulnerability** (a private GitHub advisory
   that only the maintainers can read).
2. Say what you found, how to reproduce it, which version, and what an attacker could do with it.

You will get a first answer within 7 days. We will agree a fix and a disclosure date with you, and credit you
in the release notes if you want.

## What counts

Things we especially want to hear about:

- Anything that makes WiseMann send document text, questions, answers or file names off the computer. The only
  outbound traffic by design is model downloads from the allow-listed hosts, the local model servers you
  configure and, only if you turn on "Check for updates" (off by default), one request a day for the newest
  release number of this project (`wm-models/src/net.rs`).
- A way for an AI agent or another app to use WiseMann without the user's approval (the agent switch, client
  approval, and confirmation prompts are described in `specs/04-agent-interface.md`).
- A way to read or write files outside the folders the user added, or to run code through a crafted document.
- A way to make the app cite text that is not in the user's documents.
- Problems in the signed, notarized release (a tampered DMG, a missing Hardened Runtime flag).

## Not in scope

- Anything that needs an attacker who already controls the user's account or the unlocked Mac.
- The content or the quality of a model's answers. Every answer is checked against the cited passages, but that
  is a safeguard, not a guarantee; report cases where it fails as ordinary issues.
- Vulnerabilities in a dependency that do not affect WiseMann. Report those upstream.

Releases are checked with `cargo deny` and `cargo audit` in CI.
