# Rust Port Architecture Analysis

## Core execution model
- Python CLI (`tldr/cli.py`) is a monolithic argparse dispatcher with command-local helper closures.
- Most heavy operations are synchronous and file-system bound; daemon mode adds long-running process semantics.
- Cache lifecycle is implicit in `.tldr/*` files and dirty-flag markers.

## Data flow graph
1. CLI arg parsing
2. Project/language resolution (auto/all/cached)
3. Ignore-spec materialization (`.tldrignore`, `.gitignore`, CLI flags)
4. Analysis layer invocation (AST → calls → CFG/DFG/PDG depending on command)
5. Optional cache update + dirty flag reset
6. JSON/text output

## Implicit assumptions
- Unknown extensions default to Python in multiple places.
- Cache files are trusted unless decode mismatch.
- Command outputs are consumed by tooling expecting stable JSON keys.
- Per-project daemon socket naming assumes path hash stability.

## Error handling model
- Broad `try/except` in CLI dispatch; falls back to fresh rebuild on many cache errors.
- Many operations degrade softly (warnings) rather than fail-fast.
- External tooling (tree-sitter bindings, model downloads) may fail lazily.

## Edge cases
- Syntax errors in source files return partial structures.
- Language mismatch between cache and requested command triggers rebuild.
- Dirty-file patching can race with file deletion.
- Windows loader behavior requires early tree-sitter imports.

## API surface
- CLI commands: tree, structure, search, extract, context, cfg, dfg, slice, calls, impact, dead, arch, imports, importers, change-impact, diagnostics, warm, semantic, daemon.

## CLI behavior
- Default JSON pretty-print for most commands.
- Optional shell completion if `shtab` exists.
- Hidden first-run Swift tip side effect via marker file in `$HOME`.

## Failure scenarios
- Corrupted cache JSON.
- Missing parser dependencies.
- Daemon socket conflicts.
- Embedding model download failures.

## Bottlenecks
- Repeated file scans for independent commands.
- Python object overhead in deep graph traversals.
- Monolithic CLI module makes selective optimization difficult.

## Structural weaknesses
- Tight coupling between CLI and orchestration logic.
- Weakly typed dict-heavy contracts.
- Mixed output responsibilities (analysis + formatting interleaved).

## Undocumented implicit contracts
- `.tldr/languages.json` determines `auto` behavior for many commands.
- `impact` error shape differs from success shape.
- Some commands silently coerce missing language to Python.
