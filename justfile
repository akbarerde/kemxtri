# Common commands. `just` is optional: every recipe wraps a pnpm script or a
# cargo command that works on its own. Run `just` to list them.

default:
    @just --list

# Install JavaScript dependencies.
install:
    pnpm install --frozen-lockfile

# Start the local PostgreSQL service (port 5433). Needs a root `.env`.
db:
    pnpm dev:db

# Run the Core API and the Core Worker (each in its own terminal).
api:
    pnpm dev:api

worker:
    pnpm dev:worker

# The full gate: typecheck, lint, build, format check, Clippy and rustfmt.
check:
    pnpm check

# Tests of the server workspace (needs PostgreSQL; see services/core/api/README.md).
test:
    cargo test --workspace --exclude kemxtri-console --exclude kemxtri-studio --locked -j 1

# Regenerate the OpenAPI contract, the TypeScript clients and the IPC bindings.
generate:
    pnpm api:core
    pnpm api:client
    pnpm organizer:types
    pnpm bindings

# Build the Windows installers.
installers:
    pnpm console:build
    pnpm studio:build
