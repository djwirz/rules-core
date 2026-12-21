# 6. Wheels are released by tag, and the binding guards every call

Date: 2026-12-21
Status: Accepted. Builds on ADR 0003 (ship a prebuilt wheel); it does not change that decision.

## Context
ADR 0003 chose a prebuilt `abi3-py314` wheel from a GitHub Release, pinned by hash in crapless, and left the release steps to slice 5.

## Decision
- **Release by tag.** `.github/workflows/release.yml` runs on a tag `v*`. It builds wheels for Linux (`manylinux`, x86-64), macOS Intel and macOS Apple silicon, runs the wheel tests against each, and attaches them to a GitHub Release with a `SHA256SUMS` file. Run by hand (`workflow_dispatch`) it builds and tests but publishes nothing. Only the publish job has write permission. Tags are pushed by Dan, never by CI.
- **Every pull request** builds the real `manylinux` wheel and runs the wheel tests on a clean Python 3.14, which closes slice 2's gap (a plain Ubuntu wheel).
- **A guard at the boundary.** Each of the four functions runs inside `catch_unwind`. A panic that escaped the core becomes `{"code":"malformed","ok":false,"reason":"internal error"}` and a line on stderr. The core denies panicking code, so this is the last line of defence (spec §13), and it needs panics to unwind: the workspace must never set `panic = "abort"`. The GIL is released while the core runs.

## Consequences
- A new wheel is a version bump, a tag and a reviewed one-line change in crapless's pin.
- Intel macOS is built because the laptop in use is Intel; the runner label may need changing as GitHub retires images.
- A swallowed panic would hide a bug from callers, so the stderr line matters, and the differential run in crapless is what should find the cause.
