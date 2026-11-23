# Kemxtri

A web application built with [TanStack Start](https://tanstack.com/start) and a shared design system based on [shadcn/ui](https://ui.shadcn.com), organized as a pnpm + Turborepo monorepo.

![TypeScript](https://img.shields.io/badge/TypeScript-6-3178C6?logo=typescript&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)
![TanStack Start](https://img.shields.io/badge/TanStack_Start-Vite_8-FF4154)
![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS-4-06B6D4?logo=tailwindcss&logoColor=white)
![pnpm](https://img.shields.io/badge/pnpm-11-F69220?logo=pnpm&logoColor=white)

## Tech stack

| Area          | Tools                                                                                                                                |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| Framework     | [TanStack Start](https://tanstack.com/start) + [TanStack Router](https://tanstack.com/router) (file-based routing), React 19, Vite 8 |
| UI            | [shadcn/ui](https://ui.shadcn.com) (`base-nova` style) on [Base UI](https://base-ui.com) primitives                                  |
| Styling       | Tailwind CSS v4 (CSS-first config), `tw-animate-css`, `class-variance-authority`                                                     |
| Icons & fonts | [Tabler Icons](https://tabler.io/icons), [Geist](https://vercel.com/font) (self-hosted)                                              |
| Tooling       | pnpm workspaces, Turborepo, TypeScript (strict), ESLint (TanStack config), Prettier                                                  |

## Getting started

### Prerequisites

- **Node.js** ≥ 22.13 (required by pnpm 11)
- **pnpm** 11 (the exact version is pinned in `package.json` via `packageManager`; run `corepack enable` to use it automatically)

### Install and run

```bash
pnpm install
pnpm dev
```

The web app runs at [http://localhost:3000](http://localhost:3000).

## Scripts

Run from the repository root. Turborepo runs each task across all workspaces.

| Command          | Description                                   |
| ---------------- | --------------------------------------------- |
| `pnpm dev`       | Start the development server                  |
| `pnpm build`     | Build all workspaces for production           |
| `pnpm typecheck` | Type-check all workspaces with `tsc --noEmit` |
| `pnpm lint`      | Lint all workspaces with ESLint               |
| `pnpm format`    | Format `.ts`/`.tsx` files with Prettier       |

To run a script in a single workspace, use a filter, e.g. `pnpm --filter web dev` or `pnpm --filter @workspace/ui typecheck`.

## Project structure

```
kemxtri/
├── apps/
│   └── web/                      # TanStack Start app (Vite, port 3000)
│       └── src/routes/           # File-based routes
├── packages/
│   └── ui/                       # Shared design system, imported as @workspace/ui
│       └── src/
│           ├── components/       # shadcn/ui components
│           ├── hooks/            # Shared React hooks
│           ├── lib/              # Utilities
│           └── styles/
│               └── globals.css   # Design tokens (source of truth)
├── docs/
│   └── DESIGN.md                 # Design system documentation
├── turbo.json
└── pnpm-workspace.yaml
```

## Design system

The UI is based on the shadcn/ui preset [`balE`](https://ui.shadcn.com/create?preset=balE): **Nova** style (compact), **Neutral** palette, **Geist** font, **Tabler** icons, 10px base radius. All shadcn/ui components from the `base-nova` registry are installed in `packages/ui`.

Read [docs/DESIGN.md](docs/DESIGN.md) before building UI. It covers color tokens, typography, spacing, component specs, dark mode, and accessibility rules.

### Using components

Import components, hooks, and utilities from the `@workspace/ui` package:

```tsx
import { Button } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"

export function SaveButton({ className }: { className?: string }) {
  return <Button className={cn("w-full", className)}>Save changes</Button>
}
```

### Adding or updating components

Target the UI package (`-c packages/ui`) when running the shadcn CLI:

```bash
pnpm dlx shadcn@latest add <component> -c packages/ui
```

> [!IMPORTANT]
> Don't use `-c apps/web`. With that target, registry hooks such as `use-mobile` end up in the app, and the shared components import them through an app-only alias, which breaks `@workspace/ui`. See [docs/DESIGN.md §15](docs/DESIGN.md#15-workflow--code-rules) for details.

## Code style

- **Prettier:** no semicolons, double quotes, trailing commas (`es5`), 80-character lines. Tailwind classes are sorted automatically, including inside `cn()` and `cva()`.
- **ESLint:** `@tanstack/eslint-config`.
- **TypeScript:** strict mode in every workspace.
- **UI copy and documentation:** English.

- **Generated components:** shadcn/ui files in `packages/ui` are kept identical to the registry, so two type-aware ESLint rules are relaxed for them in [packages/ui/eslint.config.js](packages/ui/eslint.config.js).

## Contributing

Contributions are limited to authorized team members and collaborators.

1. Create a feature branch from the default branch.
2. Follow [docs/DESIGN.md](docs/DESIGN.md) for any UI work.
3. Run `pnpm typecheck`, `pnpm lint`, and `pnpm build` before opening a pull request.
4. Write commit messages using [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, …).

## Security

Please don't report vulnerabilities in public issues. Use the repository's **Security** tab → **Report a vulnerability**, as described in [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 KEMXTRI. All rights reserved.

This is proprietary software; see [LICENSE](LICENSE). Third-party components remain under their own licenses.
