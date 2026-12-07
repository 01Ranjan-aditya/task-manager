# AI usage

> Fill in the bracketed parts honestly before submitting. Reviewers will ask you to explain
> the code, so make sure everything listed under "generated" is something you have read and
> can walk through.

## Tools used

- **Claude (Anthropic)** — generated the initial project scaffold: backend modules, SQL
  migration, integration tests, React frontend, README, validation script and CI workflow.
- [Any other tools you used, e.g. GitHub Copilot in the editor, ChatGPT for a specific question]

## What the AI produced

- Backend architecture and layering (`routes` → `auth`/`cache`/`mailer` → `repo`), and most of
  the Rust code.
- The 2FA design: HMAC-hashed codes, atomic single-use consumption, attempt limit.
- The cache design: per-user keys, invalidation of old and new assignees, Redis with in-memory
  fallback.
- The integration test suite and `scripts/validate.sh`.
- The React components, API layer and styling.

## What I changed or verified manually

- [e.g. Fixed compile errors after the first `cargo build`: …]
- [e.g. Ran `cargo test` and `./scripts/validate.sh`; fixed …]
- [e.g. Changed the seed passwords / UI wording / task ordering because …]
- [e.g. Took the screenshots and pasted the real view-my-tasks response into the README]
- [Anything you refactored, renamed or simplified]

## How I checked the result

- `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test` (unit + integration)
- `./scripts/validate.sh` against the running API
- Manual run of the workflow in the browser
