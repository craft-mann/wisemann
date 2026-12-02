## What and why

<!-- What changed, and why. Link the issue. Cite requirement ids (FR-ASK-03, NFR-PERF-02). -->

## Checklist

- [ ] `make check` passes (fmt, clippy `-D warnings`, tests); `make deny` if dependencies changed
- [ ] A user-facing action comes with its CLI command, MCP tool and UI together (parity tests pass)
- [ ] New strings exist in both `en` and `vi`
- [ ] No hard-coded colours or pixel font sizes in views; generated design files not hand-edited
- [ ] No new outbound network traffic; logs hold no document text
- [ ] `Cargo.lock` changed? Ran `python3 scripts/third-party-licenses.py`
- [ ] UI change? Checked light, dark, English and Vietnamese (`tests/manual/ui-sweep.js`)
- [ ] Specs not edited to make a test pass (propose spec changes here instead)
