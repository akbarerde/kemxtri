# Common commands. `just` is optional: every recipe wraps a pnpm script or a
# cargo command that works on its own. Run `just` to list them.

default:
    @just --list

# Install JavaScript dependencies.
install:
    pnpm install --frozen-lockfile

# The full gate: typecheck, lint, build, format check, Clippy and rustfmt.
check:
    pnpm check

# Rust tests for the Studio workspace.
test:
    cargo test --workspace --locked -j 1

# Regenerate the TypeScript API client (from contracts/) and the IPC bindings.
generate:
    pnpm api:client
    pnpm bindings

# Build the Studio Windows installer.
installers:
    pnpm studio:build
