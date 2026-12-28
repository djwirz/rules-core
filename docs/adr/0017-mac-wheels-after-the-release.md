# 17. Publish without waiting for the Mac wheels

Date: 2026-12-28
Status: Accepted

## Context
A release waited for all three wheel builds. GitHub could not find a runner for a Mac build in two releases (`v0.3.0` and `v0.5.0`), so nothing was published, including the files that need no Mac: the Linux wheel the live crapless server runs on and both WebAssembly packages.

## Options considered
1. **Publish after the Linux and WebAssembly builds; attach the Mac wheels when built.**
2. **Keep waiting for all of them** and rerun or publish by hand when one stalls.
3. **Drop the Mac wheels:** crapless pins both for its owner's Macs.
4. **Cross-build the Mac wheels on Linux:** no Mac runner needed, but they could not be tested before release.

## Decision
Option 1. The wheels are the same three as ADR 0003, each still installed and tested on its own platform before it is added.

## Why
A shortage of one kind of runner now delays only what needs that runner.

## Consequences
- A release can lack a Mac wheel for a while, or for good if nobody reruns the job. crapless cannot move to such a release until both are attached.
- `SHA256SUMS` gains lines after the release is first published. Lines already there do not change.
- The workflow run still shows as failed when a Mac build fails, which is the reminder to rerun it.
