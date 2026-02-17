# Parity Differences

This first Rust-native cut covers production-grade parity for high-frequency local workflows:
- `tree`
- `search`
- `structure`
- `extract`

## Intentional deviations
- Advanced graph and daemon commands from Python (`cfg`, `dfg`, `slice`, `semantic`, `daemon`, etc.) are not yet exposed by the Rust CLI.
- Rust output is deterministic when enabled and normalized around typed schemas.
- Rust `structure` uses regex-backed symbol extraction rather than parser-specific ASTs in this iteration.

## Validation strategy
- Cross-implementation parity test checks Rust-extracted symbols are present in Python output for a common fixture.
- Snapshot tests lock JSON contracts for stability.
