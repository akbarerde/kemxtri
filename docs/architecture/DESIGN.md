# DESIGN.md — KEMXTRI Design System

> The KEMXTRI design system is based on the **shadcn/ui preset `b3QwSmxns`** (style **Nova**, **Zinc** base, **Lime** theme and charts, **Geist** font, **Tabler** icons), built on **Base UI** + **Tailwind CSS v4**.

| Item                 | Value                                                                                                                                                                                                           |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Preset               | `b3QwSmxns` → [ui.shadcn.com/create?preset=b3QwSmxns](https://ui.shadcn.com/create?preset=b3QwSmxns)                                                                                                            |
| Component style      | `base-nova` (Base UI primitives + Nova style)                                                                                                                                                                   |
| Source of truth      | [packages/ui/components/src/styles/globals.css](../../packages/ui/components/src/styles/globals.css)                                                                                                                                     |
| shadcn config        | [packages/ui/components/components.json](../../packages/ui/components/components.json), [apps/native/console/components.json](../../apps/native/console/components.json), [apps/web/organizer/components.json](../../apps/web/organizer/components.json) |
| Component location   | [packages/ui/components/src/components/](../../packages/ui/components/src/components/) → `@kemxtri/ui/components/*`                                                                                                                    |
| Verified CLI version | `shadcn@4.23.0` (`shadcn preset resolve` → `b3QwSmxns`)                                                                                                                                                         |

If this document and `globals.css` disagree, **`globals.css` wins**. Update this document to match.

---

## Table of Contents

1. [Design Principles](#1-design-principles)
2. [Preset `b3QwSmxns` Configuration](#2-preset-b3qwsmxns-configuration)
3. [Color](#3-color)
4. [Typography](#4-typography)
5. [Spacing & Sizing](#5-spacing--sizing)
6. [Radius](#6-radius)
7. [Elevation, Borders & Surfaces](#7-elevation-borders--surfaces)
8. [Iconography](#8-iconography)
9. [Motion](#9-motion)
10. [States & Interaction](#10-states--interaction)
11. [Component Specifications](#11-component-specifications)
12. [Layout](#12-layout)
13. [Dark Mode](#13-dark-mode)
14. [Accessibility](#14-accessibility)
15. [Workflow & Code Rules](#15-workflow--code-rules)
16. [New UI Checklist](#16-new-ui-checklist)

---

## 1. Design Principles

Preset `b3QwSmxns` produces an interface that is **compact and calm, with one lime accent**. Its visual character comes from these choices:

1. **Compact (Nova).** Controls are 32px tall (`h-8`), with 10px horizontal padding and 6px gaps. This suits information-dense apps such as dashboards, internal tools, and long forms. Do not add padding to base components. If you need more room, add it in the layout.
2. **Zinc first, lime for the main action.** Almost the entire UI uses Tailwind's zinc gray scale (a faint cool tint, chroma ≤ 0.016). Lime (`primary`) marks the main action and selected or checked states, and colors the charts. Red marks `destructive`. Build hierarchy with lightness contrast, size, and weight, not hue.
3. **Flat, thinly layered.** Surfaces are separated by a 1px translucent _ring_ (`ring-foreground/10`) and `muted/50` backgrounds. Shadows are reserved for floating layers (popover, menu, sheet).
4. **Two type families.** Geist Variable for text and Bricolage Grotesque Variable for headings (`font-heading`, see [§4.1](#41-font-family)). Emphasis uses `font-medium` (500), not bold.
5. **Subtle accent (menu accent: subtle).** Active or highlighted items use a light gray `bg-accent`, not the full primary color.
6. **Semantic tokens only.** Components may only use semantic tokens (`bg-primary`, `text-muted-foreground`, etc.), never raw colors (`bg-zinc-900`, `bg-lime-400`, `#18181b`).

---

## 2. Preset `b3QwSmxns` Configuration

Output of `shadcn preset decode b3QwSmxns`:

| Preset option | Value     | Effect in code                                                                                   |
| ------------- | --------- | ------------------------------------------------------------------------------------------------ |
| `style`       | `nova`    | Compact sizing: `h-8` controls, `px-2.5`, `gap-1.5`, 16px card spacing                           |
| `baseColor`   | `zinc`    | Zinc gray scale for background, border, muted, accent                                            |
| `theme`       | `lime`    | `primary` = lime (lime-400 light / lime-500 dark) with dark lime text; `sidebar-primary` is lime |
| `chartColor`  | `lime`    | `--chart-1..5` are a lime ramp (lime-300 → lime-800)                                             |
| `font`        | `geist`   | `@fontsource-variable/geist` → `--font-sans: 'Geist Variable', sans-serif`                       |
| `fontHeading` | `inherit` | Preset default. **Overridden by this repo**: `--font-heading` is Bricolage Grotesque (see §4.1)  |
| `iconLibrary` | `tabler`  | `@tabler/icons-react`                                                                            |
| `radius`      | `default` | `--radius: 0.625rem` (10px)                                                                      |
| `menuColor`   | `default` | Menus/popups use plain `bg-popover` (not inverted, not translucent/blurred)                      |
| `menuAccent`  | `subtle`  | Focused/highlighted menu items use `bg-accent text-accent-foreground`                            |

Project settings that are **not** encoded in the preset but apply to this repo:

| Option           | Value                                                                                         |
| ---------------- | --------------------------------------------------------------------------------------------- |
| Base library     | `base`, i.e. [Base UI](https://base-ui.com) (`@base-ui/react`)                                |
| CSS variables    | `true`                                                                                        |
| RTL              | `false`                                                                                       |
| Pointer cursor   | enabled: `button` & `[role="button"]` get `cursor: pointer`                                   |
| Heading font     | Bricolage Grotesque Variable (`shadcn preset resolve` reports it as a `fontHeading` fallback) |
| Framework        | TanStack Router (Vite SPA), pnpm + Turborepo monorepo                                         |
| Content language | English (UI copy and documentation)                                                           |

### Styling stack

| Package                    | Purpose                                                                                                           |
| -------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `tailwindcss` v4           | Utility CSS, CSS-first configuration via `@theme inline`                                                          |
| `shadcn/tailwind.css`      | Custom variants (`data-open`, `data-checked`, …), `no-scrollbar` and `scroll-fade` utilities, accordion keyframes |
| `tw-animate-css`           | Animation utilities: `animate-in/out`, `fade-*`, `zoom-*`, `slide-in-from-*`                                      |
| `class-variance-authority` | Component variant definitions (`cva`)                                                                             |
| `cn`                       | Joins and merges Tailwind classes (`cn()`)                                                                        |
| `@base-ui/react`           | Accessible headless primitives                                                                                    |

---

## 3. Color

### 3.1 Token architecture

There are three layers:

```
:root / .dark            →  @theme inline                     →  Tailwind utilities
--primary: oklch(...)    →  --color-primary: var(--primary)   →  bg-primary, text-primary, ring-primary/50
```

- Raw values are defined **once**, in `:root` (light) and `.dark` (dark).
- `@theme inline` maps each token into Tailwind's `--color-*` namespace, so every utility (`bg-*`, `text-*`, `border-*`, `ring-*`, `fill-*`) and opacity modifier (`/50`) is available automatically.
- All colors use **OKLCH**. The hex column below is the sRGB conversion for reference; the values are identical to Tailwind's `zinc` (grays) and `lime` (primary, charts) palettes.

### 3.2 Semantic tokens: Light mode (`:root`)

| Token                  | OKLCH                        | Hex       | ≈ Tailwind | Usage                                                                |
| ---------------------- | ---------------------------- | --------- | ---------- | -------------------------------------------------------------------- |
| `background`           | `oklch(1 0 0)`               | `#ffffff` | white      | Page background                                                      |
| `foreground`           | `oklch(0.141 0.005 285.823)` | `#09090b` | zinc-950   | Primary text                                                         |
| `card`                 | `oklch(1 0 0)`               | `#ffffff` | white      | Card background                                                      |
| `card-foreground`      | `oklch(0.141 0.005 285.823)` | `#09090b` | zinc-950   | Text on cards                                                        |
| `popover`              | `oklch(1 0 0)`               | `#ffffff` | white      | Popover, menu, dialog, sheet background                              |
| `popover-foreground`   | `oklch(0.141 0.005 285.823)` | `#09090b` | zinc-950   | Text on popovers                                                     |
| `primary`              | `oklch(0.841 0.238 128.85)`  | `#9ae600` | lime-400   | Primary actions (default Button, Badge, checked Checkbox, Switch on) |
| `primary-foreground`   | `oklch(0.405 0.101 131.063)` | `#35530e` | lime-900   | Text on `primary`                                                    |
| `secondary`            | `oklch(0.967 0.001 286.375)` | `#f4f4f5` | zinc-100   | Secondary actions                                                    |
| `secondary-foreground` | `oklch(0.21 0.006 285.885)`  | `#18181b` | zinc-900   | Text on `secondary`                                                  |
| `muted`                | `oklch(0.967 0.001 286.375)` | `#f4f4f5` | zinc-100   | Subdued backgrounds: ghost hover, card footer, skeleton              |
| `muted-foreground`     | `oklch(0.552 0.016 285.938)` | `#71717b` | zinc-500   | Secondary text: descriptions, placeholders, menu labels              |
| `accent`               | `oklch(0.967 0.001 286.375)` | `#f4f4f5` | zinc-100   | Highlight for focused menu/select items                              |
| `accent-foreground`    | `oklch(0.21 0.006 285.885)`  | `#18181b` | zinc-900   | Text on `accent`                                                     |
| `destructive`          | `oklch(0.577 0.245 27.325)`  | `#e7000b` | red-600    | Errors, dangerous actions, invalid state                             |
| `border`               | `oklch(0.92 0.004 286.32)`   | `#e4e4e7` | zinc-200   | Default border (applied globally to `*`)                             |
| `input`                | `oklch(0.92 0.004 286.32)`   | `#e4e4e7` | zinc-200   | Input borders, switch track when off                                 |
| `ring`                 | `oklch(0.705 0.015 286.067)` | `#9f9fa9` | zinc-400   | Focus ring (used at `/50`)                                           |

### 3.3 Semantic tokens: Dark mode (`.dark`)

| Token                  | OKLCH                        | Hex / effective value | ≈ Tailwind |
| ---------------------- | ---------------------------- | --------------------- | ---------- |
| `background`           | `oklch(0.141 0.005 285.823)` | `#09090b`             | zinc-950   |
| `foreground`           | `oklch(0.985 0 0)`           | `#fafafa`             | zinc-50    |
| `card`                 | `oklch(0.21 0.006 285.885)`  | `#18181b`             | zinc-900   |
| `card-foreground`      | `oklch(0.985 0 0)`           | `#fafafa`             | zinc-50    |
| `popover`              | `oklch(0.21 0.006 285.885)`  | `#18181b`             | zinc-900   |
| `popover-foreground`   | `oklch(0.985 0 0)`           | `#fafafa`             | zinc-50    |
| `primary`              | `oklch(0.768 0.233 130.85)`  | `#7ccf00`             | lime-500   |
| `primary-foreground`   | `oklch(0.405 0.101 131.063)` | `#35530e`             | lime-900   |
| `secondary`            | `oklch(0.274 0.006 286.033)` | `#27272a`             | zinc-800   |
| `secondary-foreground` | `oklch(0.985 0 0)`           | `#fafafa`             | zinc-50    |
| `muted`                | `oklch(0.274 0.006 286.033)` | `#27272a`             | zinc-800   |
| `muted-foreground`     | `oklch(0.705 0.015 286.067)` | `#9f9fa9`             | zinc-400   |
| `accent`               | `oklch(0.274 0.006 286.033)` | `#27272a`             | zinc-800   |
| `accent-foreground`    | `oklch(0.985 0 0)`           | `#fafafa`             | zinc-50    |
| `destructive`          | `oklch(0.704 0.191 22.216)`  | `#ff6467`             | red-400    |
| `border`               | `oklch(1 0 0 / 10%)`         | white at 10%          | —          |
| `input`                | `oklch(1 0 0 / 15%)`         | white at 15%          | —          |
| `ring`                 | `oklch(0.552 0.016 285.938)` | `#71717b`             | zinc-500   |

Dark mode notes:

- `card` and `popover` are **lighter** than `background` (`#18181b` on `#09090b`). In dark mode, elevation is expressed by a lighter surface.
- `border` and `input` are **semi-transparent**, so they adapt to whatever surface they sit on.
- `primary` is a **light lime in both modes** (lime-400 light, lime-500 dark) and always carries dark lime text (`primary-foreground`, lime-900). Never put white text on `primary`, and never use `primary` as a text color on light surfaces (see [§14](#14-accessibility)).

### 3.4 Sidebar

| Token                        | Light                  | Dark                   |
| ---------------------------- | ---------------------- | ---------------------- |
| `sidebar`                    | `#fafafa` zinc-50      | `#18181b` zinc-900     |
| `sidebar-foreground`         | `#09090b` zinc-950     | `#fafafa` zinc-50      |
| `sidebar-primary`            | **`#5ea500` lime-600** | **`#7ccf00` lime-500** |
| `sidebar-primary-foreground` | `#f7fee7` lime-50      | `#192e03` lime-950     |
| `sidebar-accent`             | `#f4f4f5` zinc-100     | `#18181b` zinc-900     |
| `sidebar-accent-foreground`  | `#18181b` zinc-900     | `#fafafa` zinc-50      |
| `sidebar-border`             | `#e4e4e7` zinc-200     | white at 10%           |
| `sidebar-ring`               | `#9f9fa9` zinc-400     | `#71717b` zinc-500     |

> ⚠️ In light mode `sidebar-primary` is a **darker** lime than `primary` and takes **near-white** text, unlike `primary`. That pair is only 2.96 : 1, so use it for icons or tiles, not small text. Nothing in the repo uses `sidebar-primary` today.

### 3.5 Charts (`chartColor: lime`)

Identical in light and dark:

| Token     | OKLCH                        | Hex       | ≈ Tailwind | On `card`, light | On `card`, dark |
| --------- | ---------------------------- | --------- | ---------- | ---------------- | --------------- |
| `chart-1` | `oklch(0.897 0.196 126.665)` | `#bbf451` | lime-300   | 1.30 : 1 ❌      | 13.6 : 1        |
| `chart-2` | `oklch(0.768 0.233 130.85)`  | `#7ccf00` | lime-500   | 1.96 : 1 ❌      | 9.07 : 1        |
| `chart-3` | `oklch(0.648 0.2 131.684)`   | `#5ea500` | lime-600   | 3.06 : 1         | 5.80 : 1        |
| `chart-4` | `oklch(0.532 0.157 131.589)` | `#497d00` | lime-700   | 4.96 : 1         | 3.57 : 1        |
| `chart-5` | `oklch(0.453 0.124 130.933)` | `#3c6300` | lime-800   | 7.05 : 1         | 2.51 : 1 ⚠️     |

Guidelines:

- This palette is a **single-hue lime ramp**. It works for sequential data or for at most 2–3 series spaced far apart.
- Only `chart-3` and `chart-4` reach 3 : 1 on `card` in **both** modes. Use `chart-3` for a single series (the dashboard's export activity chart does). `chart-1` and `chart-2` almost disappear on white; `chart-5` is weak on the dark card.
- Never distinguish series by color **alone**. Add direct labels, patterns, or markers.
- If you need many categories, change the preset's `chartColor` (see [§15.4](#154-changing-the-preset)) instead of adding hex values by hand.

### 3.6 Opacity modifier conventions

Nova uses opacity modifiers consistently. Reuse the same recipes:

| Recipe                                    | Usage                                                           |
| ----------------------------------------- | --------------------------------------------------------------- |
| `ring-1 ring-foreground/10`               | Surface edge (Card, Dialog, Popover, Menu)                      |
| `ring-3 ring-ring/50` + `border-ring`     | Focus visible                                                   |
| `ring-3 ring-destructive/20` (dark `/40`) | Invalid state                                                   |
| `bg-muted/50`                             | Card/Dialog footer, table row hover                             |
| `bg-primary/80`                           | Default Button hover                                            |
| `bg-destructive/10` (dark `/20`)          | Destructive Button/Badge background (_tinted_ style, not solid) |
| `bg-input/30` (dark)                      | Input and outline button background in dark mode                |
| `bg-black/10` + `backdrop-blur-xs`        | Dialog/Sheet overlay                                            |
| `outline-ring/50`                         | Default outline on every element (base layer)                   |

### 3.7 Color usage rules

**Do**

- Always pair `X` with `X-foreground` (`bg-primary text-primary-foreground`).
- Use `text-muted-foreground` for secondary text and `text-foreground` for primary text.
- Use `destructive` only for errors, delete/irreversible actions, and validation.

**Don't**

- Use raw palette colors (`bg-zinc-800`, `text-lime-600`, `text-red-500`, hex, inline `oklch()`) in components.
- Use `primary` for decoration. `primary` signals "the main action".
- Use `text-primary` for text. Lime on a light surface is 1.54 : 1. Use `text-foreground` (plus an underline for links).
- Add a new token without updating `:root`, `.dark`, **and** `@theme inline` together.

> **Status colors (success/warning/info).** This preset does not provide them. If you need them, add new semantic tokens (e.g. `--success`, `--success-foreground`, `--warning`, …) in all three places above and document them in this section. Do not use `text-green-600` and the like directly.

---

## 4. Typography

### 4.1 Font family

| Token            | Value                                        | Utility                           |
| ---------------- | -------------------------------------------- | --------------------------------- |
| `--font-sans`    | `'Geist Variable', sans-serif`               | `font-sans` (default on `<html>`) |
| `--font-heading` | `'Bricolage Grotesque Variable', sans-serif` | `font-heading`                    |
| `--font-mono`    | `'Geist Mono Variable', monospace`           | `font-mono`                       |

- All three fonts are bundled locally as variable fonts: `@fontsource-variable/geist`, `@fontsource-variable/geist-mono`, and `@fontsource-variable/bricolage-grotesque`. No requests go to Google Fonts.
- Use `font-mono` for codes, sequential numbers, file paths, and other machine values.
- Registry components that use `cn-font-heading` are rewritten by the CLI to `font-heading`. Use `font-heading` for every heading so the heading font can later be swapped in one place.
- The preset's `fontHeading` is `inherit` (headings in Geist). This repo overrides `--font-heading` in `globals.css`. A full `shadcn apply` resets that override, so apply presets with `--only theme` (see [§15.4](#154-changing-the-preset)).

### 4.2 Size scale

Uses Tailwind v4's default scale:

| Utility         | Size / line-height | Usage in Nova                                                                  |
| --------------- | ------------------ | ------------------------------------------------------------------------------ |
| `text-xs`       | 12px / 16px        | Badge, menu group label, tooltip, shortcut, `xs` button                        |
| `text-[0.8rem]` | 12.8px             | `sm` button                                                                    |
| `text-sm`       | 14px / 20px        | **Base UI size**: buttons, menus, cards, dialogs, tables, labels, descriptions |
| `text-base`     | 16px / 24px        | Card/Dialog/Sheet titles; input text on mobile (prevents iOS auto-zoom)        |
| `text-lg`       | 18px / 28px        | Page/section subtitle                                                          |
| `text-xl`       | 20px / 28px        | Large section title                                                            |
| `text-2xl`      | 24px / 32px        | Page title                                                                     |
| `text-3xl`+     | 30px+              | Hero/landing/KPI numbers only                                                  |

### 4.3 Recommended type hierarchy

| Role                 | Classes                                                      |
| -------------------- | ------------------------------------------------------------ |
| Page title (H1)      | `font-heading text-2xl font-semibold tracking-tight`         |
| Section title (H2)   | `font-heading text-lg font-medium`                           |
| Component title (H3) | `font-heading text-base leading-snug font-medium`            |
| Body                 | `text-sm` (default line-height)                              |
| Long body / prose    | `text-sm leading-relaxed` or `text-base leading-7`           |
| Secondary text       | `text-sm text-muted-foreground`                              |
| Form label           | `text-sm leading-none font-medium`                           |
| Caption / metadata   | `text-xs text-muted-foreground`                              |
| Tabular numbers      | add `tabular-nums`                                           |
| Inline code          | `font-mono text-[0.8125rem] bg-muted rounded-sm px-1 py-0.5` |

### 4.4 Weight

| Weight | Utility         | Usage                                                                 |
| ------ | --------------- | --------------------------------------------------------------------- |
| 400    | `font-normal`   | Body, descriptions, inputs                                            |
| 500    | `font-medium`   | **Default emphasis**: buttons, labels, component titles, badges, tabs |
| 600    | `font-semibold` | Page titles (H1) only                                                 |
| 700+   | —               | Avoid. Not used by the Nova style                                     |

### 4.5 Text rules

- Inputs & textareas: `text-base md:text-sm` (16px on mobile prevents iOS auto-zoom).
- Long Alert descriptions: `text-balance md:text-pretty`.
- Links in text: `underline underline-offset-3 hover:text-foreground` (in descriptions) or `underline-offset-4` (link variant).
- Avoid center-aligned paragraphs longer than two lines.
- UI copy is written in **English**, in sentence case ("Save changes", not "Save Changes").

---

## 5. Spacing & Sizing

### 5.1 Base scale

Tailwind v4 uses `--spacing: 0.25rem` (4px). Every spacing value is a multiple of 4px, with half steps (`.5`) for fine adjustments.

| Utility   | px    | Typical use in Nova                                            |
| --------- | ----- | -------------------------------------------------------------- |
| `0.5`     | 2     | Title–description gap (Popover/Sheet header, Alert)            |
| `1`       | 4     | Menu container padding (`p-1`), Card title gap                 |
| `1.5`     | 6     | **Icon–text gap** in buttons/menus, menu item padding          |
| `2`       | 8     | Dialog footer gap, table cell padding                          |
| `2.5`     | 10    | **Control horizontal padding** (`px-2.5`), Popover padding     |
| `3`       | 12    | Card spacing at `size="sm"`                                    |
| `4`       | 16    | **Default card spacing**, Dialog & Sheet padding, FieldSet gap |
| `5`       | 20    | Gap between Fields in a FieldGroup                             |
| `6`       | 24    | Page padding (mobile), small section spacing                   |
| `8`       | 32    | Section spacing                                                |
| `12`–`16` | 48–64 | Large block / landing spacing                                  |

### 5.2 Control heights

All interactive controls sitting in the same row **must** use the same size.

| Size      | Height   | Button                     | Icon button | Input / Select           | Effective radius       |
| --------- | -------- | -------------------------- | ----------- | ------------------------ | ---------------------- |
| `xs`      | 24px     | `h-6 px-2 text-xs`         | `size-6`    | —                        | `min(radius-md, 10px)` |
| `sm`      | 28px     | `h-7 px-2.5 text-[0.8rem]` | `size-7`    | Select `size="sm"` `h-7` | `min(radius-md, 12px)` |
| `default` | **32px** | `h-8 px-2.5 text-sm`       | `size-8`    | `h-8`                    | `rounded-lg` (10px)    |
| `lg`      | 36px     | `h-9 px-2.5`               | `size-9`    | —                        | `rounded-lg`           |

Small element sizes:

| Element        | Size                                           |
| -------------- | ---------------------------------------------- |
| Badge          | `h-5` (20px), `px-2`                           |
| Checkbox       | `size-4` (16px)                                |
| Switch default | 32 × 18.4px, 16px thumb                        |
| Switch `sm`    | 24 × 14px, 12px thumb                          |
| Tabs list      | `h-8`, `3px` padding                           |
| Table header   | `h-10`, cells `p-2`                            |
| Textarea       | `min-h-16`, `field-sizing-content` (auto-grow) |

### 5.3 Touch targets

32px controls fall below the 44px touch recommendation. To compensate:

- Checkbox & Switch already extend their hit area with an `after:-inset-x-3 after:-inset-y-2` pseudo-element.
- For touch-first (mobile) flows, consider `size="lg"` and keep at least `gap-2` between targets.

---

## 6. Radius

One base variable, `--radius: 0.625rem` (10px), with a derived scale in `@theme inline`:

| Token           | Formula        | Value    | Usage                                                                          |
| --------------- | -------------- | -------- | ------------------------------------------------------------------------------ |
| `rounded-sm`    | `radius × 0.6` | 6px      | Kbd inside tooltips, very small elements                                       |
| `rounded-md`    | `radius × 0.8` | 8px      | Menu/select items, tab triggers, tooltips, skeletons                           |
| `rounded-lg`    | `radius`       | **10px** | **Controls**: Button, Input, Select, Textarea, Popover, Menu, Alert, Tabs list |
| `rounded-xl`    | `radius × 1.4` | 14px     | **Containers**: Card, Dialog                                                   |
| `rounded-2xl`   | `radius × 1.8` | 18px     | Large containers / hero cards                                                  |
| `rounded-3xl`   | `radius × 2.2` | 22px     | Rarely used                                                                    |
| `rounded-4xl`   | `radius × 2.6` | 26px     | Badge (effectively a pill)                                                     |
| `rounded-full`  | —              | 9999px   | Switch, avatar                                                                 |
| `rounded-[4px]` | —              | 4px      | Checkbox                                                                       |

Rules:

- **Nested radius:** elements inside a container use one step smaller (Card `xl` → contents `lg` → items `md`).
- Do not use arbitrary radius values beyond those listed above. Change `--radius` if you want to change the character of the whole UI.

---

## 7. Elevation, Borders & Surfaces

Nova avoids shadows on elements that sit on the page. Shadows are only for floating layers.

| Level | Surface                           | Recipe                                                                          |
| ----- | --------------------------------- | ------------------------------------------------------------------------------- |
| 0     | Page                              | `bg-background`                                                                 |
| 1     | Card, Alert, Table container      | `bg-card ring-1 ring-foreground/10` (Card) or `border` (Alert), **no shadow**   |
| 1a    | Secondary area inside a surface   | `bg-muted/50 border-t` (CardFooter, DialogFooter)                               |
| 2     | Popover, Dropdown, Select content | `bg-popover ring-1 ring-foreground/10 shadow-md`                                |
| 3     | Sub-menu, Sheet                   | `shadow-lg`                                                                     |
| 4     | Dialog                            | `bg-popover ring-1 ring-foreground/10` + overlay `bg-black/10 backdrop-blur-xs` |
| —     | Tooltip                           | Inverted: `bg-foreground text-background`, no ring                              |

Borders:

- The base layer applies `border-border` to **every** element, so just write `border`, `border-t`, etc. without a color.
- Use `ring-1 ring-foreground/10` (not `border`) for floating container edges. Rings don't affect box size and blend well in both light and dark.
- Dividers: the `Separator` component (`h-px bg-border`) or `border-t`.

---

## 8. Iconography

### 8.1 Library

- **Tabler Icons** via `@tabler/icons-react`. Import icons individually:
  ```tsx
  import { IconPlus, IconTrash } from "@tabler/icons-react"
  ```
- Style: outline, stroke 2 (Tabler default). Do not mix in other icon libraries, and don't use filled variants except for an active state that genuinely needs to stand out.

### 8.2 Sizes

Components size the SVGs inside them automatically via the `[&_svg:not([class*='size-'])]` selector:

| Context                                     | Size                                        |
| ------------------------------------------- | ------------------------------------------- |
| Default/lg button, menu item, select, alert | `size-4` (16px)                             |
| `sm` button, checkbox indicator             | `size-3.5` (14px)                           |
| `xs` button, Badge                          | `size-3` (12px)                             |
| Large decorative icon (empty state)         | `size-8`–`size-12`, `text-muted-foreground` |

Do not add `size-*` classes to icons inside components unless you intend to override the default size.

### 8.3 Icons inside buttons

Use the `data-icon` attribute so padding on the icon side is reduced automatically:

```tsx
<Button>
  <IconPlus data-icon="inline-start" />
  Add item
</Button>

<Button variant="outline">
  Continue
  <IconArrowRight data-icon="inline-end" />
</Button>

<Button size="icon" aria-label="Delete">
  <IconTrash />
</Button>
```

Icon-only buttons **must** have an `aria-label`.

### 8.4 Standard icon mapping

| Purpose          | Tabler icon                     |
| ---------------- | ------------------------------- |
| Close            | `IconX`                         |
| Check / selected | `IconCheck`                     |
| Open select      | `IconSelector`                  |
| Chevron          | `IconChevronDown/Up/Right/Left` |
| Success          | `IconCircleCheck`               |
| Info             | `IconInfoCircle`                |
| Warning          | `IconAlertTriangle`             |
| Error            | `IconAlertOctagon`              |
| Loading          | `IconLoader` + `animate-spin`   |

---

### 8.5 Brand: KEMXTRI mark and logo

The logo and mark **must** be rendered with these components. Never add them to the repo or use them as `.svg`, `.png`, or other image files, and never substitute an icon placeholder:

```tsx
import { KemxtriLogo, KemxtriMark } from "@kemxtri/ui/brand/kemxtri"

<KemxtriLogo className="h-5 text-foreground" />
<KemxtriMark aria-hidden className="h-5" />
```

| Component     | Artwork                            | Use it for                                                       |
| ------------- | ---------------------------------- | ---------------------------------------------------------------- |
| `KemxtriMark` | The "K" mark (≈ 0.62 : 1)          | Tight spaces: sidebar header, icons, avatars                     |
| `KemxtriLogo` | The "KEMXTRI" wordmark (≈ 5.9 : 1) | Places where the name must be read: page headers, sign-in, about |

- **Name:** the brand is always written **KEMXTRI** (all caps) in UI copy, titles, and docs, for example "KEMXTRI Console" and "KEMXTRI for Organizers". Code identifiers keep their language's conventions (`KemxtriLogo`, `kemxtri-console`, `com.kemxtri.console`).
- **Source of truth:** the components in [packages/ui/components/src/brand/kemxtri.tsx](../../packages/ui/components/src/brand/kemxtri.tsx). Their geometry was copied exactly from the original artwork; never edit the path data except to replace the artwork as a whole.
- **Color:** both are filled with `currentColor`. Set the color with a text token (`text-foreground`, or `text-primary-foreground` on a `bg-primary` surface). Never use `primary` itself (lime is unreadable on light surfaces), chart or status colors, gradients, or effects on the brand. The Console's launch screen inks the logo with `--foreground` for the same reason.
- **Size:** set the height only (`h-*`); width follows the aspect ratio. Default `h-6`; minimum `h-4` (16 px) so the wordmark stays legible. Inside components that force icon sizes (such as `SidebarMenuButton`), override with `h-5! w-auto!`.
- **Accessibility:** they are labelled "KEMXTRI" (`role="img"`) by default; pass `label` to change it. Pass `aria-hidden` when visible text next to it already names the product.
- **The only exception** is the app icon and favicon (the mark on a dark gradient tile): browsers and Windows can only load files, so they stay as `apps/*/*/public/favicon.{svg,ico}` and the Console's `src-tauri/icons/`.

## 9. Motion

Motion in Nova is **fast and subtle**: animation is only for layers entering and leaving, never decoration.

| Token / recipe                         | Value                                                        | Usage                                  |
| -------------------------------------- | ------------------------------------------------------------ | -------------------------------------- |
| `duration-100`                         | 100ms                                                        | Popover, menu, select, dialog, tooltip |
| `duration-150`                         | 150ms                                                        | Sheet overlay                          |
| `duration-200 ease-in-out`             | 200ms                                                        | Sheet panel (slide in/out)             |
| `transition-all` / `transition-colors` | default 150ms                                                | Control hover & focus                  |
| Popup enter                            | `animate-in fade-in-0 zoom-in-95` + `slide-in-from-{side}-2` | Popups appearing from a trigger        |
| Popup exit                             | `animate-out fade-out-0 zoom-out-95`                         |                                        |
| Button press                           | `active:translate-y-px`                                      | Tactile feedback                       |
| Loading placeholder                    | `animate-pulse` (Skeleton)                                   |                                        |
| Accordion                              | `accordion-down/up` keyframes from `shadcn/tailwind.css`     |                                        |

Rules:

- Popups always animate from the trigger's direction (`data-[side=bottom]:slide-in-from-top-2`, etc.) with `origin-(--transform-origin)`.
- Respect `prefers-reduced-motion`: for custom animations, add `motion-reduce:animate-none` / `motion-reduce:transition-none`.
- Keep UI interaction animations under 300ms.

---

## 10. States & Interaction

Every component uses the same state recipes. Use them for custom components too.

| State                     | Class recipe                                                                                                                                                         |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Focus visible**         | `outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50`                                                                             |
| **Invalid**               | `aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40` |
| **Disabled**              | `disabled:pointer-events-none disabled:opacity-50` (inputs also `disabled:bg-input/50`, dark `/80`)                                                                  |
| **Hover (solid)**         | `hover:bg-primary/80`                                                                                                                                                |
| **Hover (ghost/outline)** | `hover:bg-muted hover:text-foreground` (dark `hover:bg-muted/50` / `hover:bg-input/50`)                                                                              |
| **Hover (secondary)**     | `hover:bg-[color-mix(in_oklch,var(--secondary),var(--foreground)_5%)]`                                                                                               |
| **Active (press)**        | `active:not-aria-[haspopup]:translate-y-px`                                                                                                                          |
| **Expanded**              | `aria-expanded:bg-muted aria-expanded:text-foreground`                                                                                                               |
| **Highlighted (menu)**    | `focus:bg-accent focus:text-accent-foreground` (menuAccent: subtle)                                                                                                  |
| **Checked**               | `data-checked:bg-primary data-checked:border-primary data-checked:text-primary-foreground`                                                                           |
| **Selected (table)**      | `data-[state=selected]:bg-muted`                                                                                                                                     |
| **Active (tab)**          | `data-active:bg-background data-active:text-foreground data-active:shadow-sm`                                                                                        |

Custom variants available from `shadcn/tailwind.css`: `data-open`, `data-closed`, `data-checked`, `data-unchecked`, `data-selected`, `data-disabled`, `data-active`, `data-horizontal`, `data-vertical`. They match both Base UI attributes (`data-open`) and Radix attributes (`data-state="open"`).

Rules:

- Mark validation with `aria-invalid="true"` on the input element, not with manual color classes.
- Use `focus-visible`, **not** `focus`, for rings, so the ring only appears during keyboard navigation.
- The base layer adds `cursor: pointer` to non-disabled `button` & `[role="button"]` elements.

---

## 11. Component Specifications

**`packages/ui/components` holds the `base-nova` components the apps use** (34 components and the `use-mobile` hook); add any other with `pnpm dlx shadcn@latest add <component> -c packages/ui/components` when a screen needs it, and remove a component (and dependencies only it used) when nothing imports it any more. The registry's `form` item is empty for Base UI; use `Field` (§11.5) for forms.

All components live in `@kemxtri/ui/components/*` and follow this pattern:

- Built on **Base UI** primitives.
- Every part has a `data-slot="component-name"` attribute for contextual styling (`has-data-[slot=card-footer]:pb-0`).
- Variants are defined with `cva`. Extra classes are merged via `cn(..., className)`.
- Polymorphism uses Base UI's **`render`** prop (not Radix's `asChild`):
  ```tsx
  <Button render={<a href="/docs" />}>Documentation</Button>
  ```

### 11.1 Button

[packages/ui/components/src/components/button.tsx](../../packages/ui/components/src/components/button.tsx)

| Variant       | Appearance                                                    | When to use                                       |
| ------------- | ------------------------------------------------------------- | ------------------------------------------------- |
| `default`     | `bg-primary text-primary-foreground`, hover `/80`             | One primary action per area/view                  |
| `secondary`   | `bg-secondary`, hover mixed with 5% foreground                | Supporting actions                                |
| `outline`     | `border-border bg-background` (dark: `bg-input/30`)           | Neutral actions, toolbars, filters                |
| `ghost`       | Transparent, hover `bg-muted`                                 | Tertiary actions, icon buttons in toolbars/tables |
| `destructive` | **Tinted**: `bg-destructive/10 text-destructive`, hover `/20` | Delete, cancel subscription, irreversible actions |
| `link`        | `text-primary underline-offset-4 hover:underline`             | Inline navigation; add `text-foreground` (§3.7)   |

Sizes: `xs` · `sm` · `default` · `lg` · `icon-xs` · `icon-sm` · `icon` · `icon-lg` (see [§5.2](#52-control-heights)).

Rules:

- At most **one** `default` Button per action group.
- To mark an `outline` Button as selected, repeat the classes with `dark:` (`border-primary bg-primary/10 dark:border-primary dark:bg-primary/10`). The variant's own `dark:border-input dark:bg-input/30` otherwise win in dark mode and the selection disappears.
- Footer order (desktop): secondary action on the left, primary action on the right (`sm:justify-end`). On mobile they stack with the primary action on top (`flex-col-reverse`).
- In Nova, destructive is tinted (translucent red background), not solid red. For critical final confirmations, still use this variant inside a confirmation Dialog.

### 11.2 Badge

`h-5 rounded-4xl px-2 text-xs font-medium`. Variants: `default`, `secondary`, `destructive` (tinted), `outline`, `ghost`, `link`. Icons `size-3`, supports `data-icon`. Use `render={<a/>}` for clickable badges; hover styles only apply when the element is an `<a>`.

### 11.3 Input & Textarea

- Input: `h-8 rounded-lg border-input bg-transparent px-2.5 py-1`, dark `bg-input/30`.
- Textarea: same, `min-h-16 py-2`, auto-grows (`field-sizing-content`).
- Placeholder: `text-muted-foreground`. Never use a placeholder as a substitute for a label.
- `text-base md:text-sm`.

### 11.4 Select

- Trigger: like Input, `w-fit`, `IconSelector` on the right (`text-muted-foreground`). `size`: `default` (h-8) / `sm` (h-7).
- Content: `rounded-lg bg-popover shadow-md ring-1 ring-foreground/10 min-w-36`, width follows the trigger (`w-(--anchor-width)`).
- Item: `rounded-md py-1 pl-1.5 pr-8 text-sm`, `IconCheck` on the right.

### 11.5 Checkbox, Switch, Label, Field

- **Checkbox:** `size-4 rounded-[4px] border-input`, checked `bg-primary`.
- **Switch:** `rounded-full`, off `bg-input` (dark `bg-input/80`), on `bg-primary`; thumb `bg-background`.
- **Label:** `text-sm leading-none font-medium`, dims automatically when its peer is disabled.
- **Field** (recommended form composition):

  ```tsx
  <FieldSet>
    {" "}
    {/* gap-4 */}
    <FieldLegend>Profile</FieldLegend>
    <FieldGroup>
      {" "}
      {/* gap-5 between fields */}
      <Field>
        <FieldLabel htmlFor="name">Full name</FieldLabel>
        <Input id="name" aria-invalid={!!error} />
        <FieldDescription>As shown on your ID.</FieldDescription>
        <FieldError>{error}</FieldError>
      </Field>
    </FieldGroup>
  </FieldSet>
  ```

  - `FieldDescription`: `text-sm text-muted-foreground`. `FieldError`: `text-sm text-destructive`.
  - A `FieldLabel` wrapping a `Field` becomes a _choice card_ (border, `hover:bg-muted/50`, checked `bg-primary/5 border-primary/30`).

### 11.6 Card

```
rounded-xl bg-card ring-1 ring-foreground/10 py-4 gap-4 text-sm   (size="sm": 12px spacing)
├─ CardHeader     px-4, grid; CardAction automatically goes to the right column
│  ├─ CardTitle        font-heading text-base leading-snug font-medium
│  └─ CardDescription  text-sm text-muted-foreground
├─ CardContent    px-4
└─ CardFooter     border-t bg-muted/50 p-4 (rounded-b-xl)
```

- Spacing is controlled by the `--card-spacing` variable (16px; 12px for `size="sm"`). Change it via `size`, not by overriding padding piece by piece.
- An image as the first child is automatically full-bleed at the top.

### 11.7 Dialog

- Overlay: `bg-black/10 backdrop-blur-xs`.
- Content: `rounded-xl bg-popover p-4 gap-4 ring-1 ring-foreground/10`, width `max-w-[calc(100%-2rem)] sm:max-w-sm` (384px). Widen with `className="sm:max-w-lg"` when needed.
- Title: `font-heading text-base leading-none font-medium`. Description: `text-sm text-muted-foreground`.
- Footer: full-bleed `bg-muted/50 border-t`, buttons `flex-col-reverse sm:flex-row sm:justify-end gap-2`.
- Close button (`IconX`) in the top-right corner (`absolute top-2 right-2`).

### 11.8 Sheet

- Panel `bg-popover shadow-lg`, sides `top | right | bottom | left` (default `right`); side panels are `w-3/4` (capped at `sm:max-w-sm`).
- Header/footer `p-4`, footer `mt-auto`.
- Slides 2.5rem + fades, `duration-200 ease-in-out`.

### 11.9 Popover

Not installed (add it with the CLI). Its registry style: `w-72 rounded-lg bg-popover p-2.5 gap-2.5 shadow-md ring-1 ring-foreground/10 text-sm`. Header: `flex flex-col gap-0.5`.

### 11.10 Dropdown Menu

- Content: `min-w-32 rounded-lg bg-popover p-1 shadow-md ring-1 ring-foreground/10`.
- Item: `gap-1.5 rounded-md px-1.5 py-1 text-sm`, focus `bg-accent` (subtle). Item `variant="destructive"`: `text-destructive`, focus `bg-destructive/10`.
- Group label: `px-1.5 py-1 text-xs font-medium text-muted-foreground`.
- Separator: `-mx-1 my-1 h-px bg-border`.
- Shortcut: `ml-auto text-xs tracking-widest text-muted-foreground`.
- `inset` → `pl-7` to align with items that have an icon/indicator.

### 11.11 Tooltip

**Inverted**: `rounded-md bg-foreground text-background px-3 py-1.5 text-xs`, `size-2.5` arrow rotated 45°. Max `max-w-xs`. Supplementary information only; never put interactive content in a tooltip.

### 11.12 Tabs

- List: `h-8 rounded-lg p-[3px] text-muted-foreground`. The `default` variant uses `bg-muted`; the `line` variant is transparent (`bg-transparent gap-1`) with an `h-0.5 bg-foreground` indicator under the active tab.
- Trigger: `rounded-md px-1.5 text-sm font-medium text-foreground/60`, active `bg-background text-foreground shadow-sm`.
- Supports vertical orientation (`data-vertical`).

### 11.13 Alert

`rounded-lg border px-2.5 py-2 text-sm`, icon in the left column (`size-4`). Variants `default` (`bg-card`) and `destructive` (`text-destructive`). `AlertAction` is positioned top-right (`absolute top-2 right-2`).

### 11.14 Table

- `w-full text-sm`; head `h-10 px-2 font-medium text-foreground`; cell `p-2`.
- Row: `border-b hover:bg-muted/50`, selected `bg-muted`. Footer `bg-muted/50 font-medium`.
- Numbers: right-aligned + `tabular-nums`.

### 11.15 Separator & Skeleton

- Separator: `bg-border`, `h-px` horizontal / `w-px` vertical.
- Skeleton: `animate-pulse rounded-md bg-muted`. Its shape and size should mimic the real content.

### 11.16 Sidebar

| Constant             | Value                                                                                 |
| -------------------- | ------------------------------------------------------------------------------------- |
| Width                | `16rem` (256px); the Console sets `18rem` (288px)                                     |
| Mobile width (sheet) | `18rem` (288px)                                                                       |
| Icon mode width      | `3rem` (48px)                                                                         |
| Toggle shortcut      | `Ctrl/⌘ + B`                                                                          |
| State persistence    | `sidebar_state` cookie, 7 days                                                        |
| Tabs                 | Footer icon bar: Studio · ERP · Chat (follow the route), Help · Settings on the right |

Uses the `sidebar-*` tokens (see [§3.4](#34-sidebar)).

In the Console the sidebar is a panel like the page (`background`, `rounded-xl`, `shadow-sm`) on the app's frame, which keeps the `sidebar` color. Under the panel, on the frame, sits the tab bar (no dividers): the tabs start flush with the panel's left edge; the active tab shows its icon and label (the others only an icon, named by a tooltip), is `background` and hangs from the panel's bottom edge with concave corners (the first tab squares the panel's bottom-left corner instead), so the two read as one; Help and Settings sit on the right as `ghost` icon buttons; the open one is lit like a hovered ghost button (`muted`), never like the active tab. `sidebar-accent` (active and hover) is therefore one step above `background`: zinc-100 in light, zinc-900 (the frame's `#18181b`) in dark.

### 11.17 Toast (Sonner)

Status icons: `IconCircleCheck`, `IconInfoCircle`, `IconAlertTriangle`, `IconAlertOctagon`, `IconLoader` (`size-4`). The registry template uses `next-themes`. In this TanStack Router project, pass the theme from the app's dark mode state to the `<Toaster />` `theme` prop instead.

---

## 12. Layout

### 12.1 Breakpoints (Tailwind defaults)

| Prefix | Min-width | Notes                                              |
| ------ | --------- | -------------------------------------------------- |
| —      | 0         | Mobile-first: write mobile styles without a prefix |
| `sm`   | 640px     | Dialog widens to `max-w-sm`, footer becomes a row  |
| `md`   | 768px     | Input text drops to `text-sm`                      |
| `lg`   | 1024px    | Sidebar becomes fixed (non-overlay)                |
| `xl`   | 1280px    |                                                    |
| `2xl`  | 1536px    |                                                    |

For components whose layout depends on container width, use container queries (`@container`, `@md:`), as `CardHeader` and `FieldGroup` already do.

### 12.2 Page structure

| Element             | Recommendation                                   |
| ------------------- | ------------------------------------------------ |
| Minimum height      | `min-h-svh`                                      |
| Page padding        | `p-4 md:p-6`                                     |
| Text content width  | `max-w-prose` / `max-w-2xl`                      |
| Form width          | `max-w-md` – `max-w-lg`                          |
| App/dashboard width | `max-w-7xl mx-auto` or full-width with a Sidebar |
| Section spacing     | `gap-6` – `gap-8`                                |
| Card grid           | `grid gap-4 sm:grid-cols-2 lg:grid-cols-3`       |

Use `flex`/`grid` + `gap-*` for spacing between elements. Avoid `margin` on reusable components.

---

## 13. Dark Mode

- Mechanism: **class-based**. `@custom-variant dark (&:is(.dark *))` applies when an **ancestor** has the `.dark` class. Put the class on `<html>`:
  ```html
  <html lang="en" class="dark"></html>
  ```
- Every token already has a dark value. Components don't need `dark:` except for opacity adjustments like those already present in the registry components.
- KEMXTRI Console follows the system theme by default, live. Settings → General has a Theme select: Light and Dark are saved and stay put; System (the default) clears the choice and follows Windows again. See [src/lib/theme.ts](../../apps/native/console/src/lib/theme.ts).
- To prevent a _flash_ on load, [public/theme-init.js](../../apps/native/console/public/theme-init.js) sets the `dark` class and `color-scheme` before the app renders. It is a file loaded from `<head>`, not an inline script, because the app's CSP (`default-src 'self'`) blocks inline scripts.
- The window starts hidden and the launch screen shows it after its first paint, so it never flashes blank.

---

## 14. Accessibility

### 14.1 Contrast (WCAG 2.x, computed from tokens)

| Pair                                             | Light           | Dark            |
| ------------------------------------------------ | --------------- | --------------- |
| `foreground` / `background`                      | 19.9 : 1 ✅     | 19.1 : 1 ✅     |
| `primary-foreground` / `primary`                 | 5.68 : 1 ✅ AA  | **4.46 : 1 ⚠️** |
| `primary` / `background` (as text or indicator)  | **1.54 : 1 ❌** | 10.2 : 1 ✅     |
| `muted-foreground` / `background`                | 4.83 : 1 ✅ AA  | 7.56 : 1 ✅     |
| `muted-foreground` / `muted`                     | **4.39 : 1 ⚠️** | 5.66 : 1 ✅     |
| `destructive` / `background`                     | 4.76 : 1 ✅ AA  | 6.88 : 1 ✅     |
| `ring` / `background` (focus indicator)          | 2.63 : 1 ⚠️     | 4.12 : 1 ✅     |
| `sidebar-primary-foreground` / `sidebar-primary` | **2.96 : 1 ⚠️** | 7.47 : 1 ✅     |

Implications:

- ❌ **`primary` is not a text color in light mode.** Lime on white is 1.54 : 1. Use `text-foreground` for text and links. Where lime marks a state (selected element, drop target, `border-primary`, `ring-primary`), pair it with a second cue such as a `bg-primary/10` tint, `aria-pressed`, or a text change.
- ⚠️ **`primary-foreground` on `primary` is 4.46 : 1 in dark mode**, just under AA (4.5) for normal text. The shadcn lime theme ships it that way. Keep text on `primary` short (button labels, badges), never paragraphs.
- ⚠️ **`muted-foreground` text on `muted`/`secondary`/`accent` backgrounds (light) fails AA for normal text.** On gray surfaces, use `text-foreground`, or make sure the text is ≥ 18.66px bold / ≥ 24px.
- The light-mode focus ring (`ring/50`) has low contrast on its own, but it is always paired with `border-ring` and a 3px ring so it stays visible. Never remove either one.
- Borders (`#e4e4e7`, 1.27 : 1) are decorative. Important input boundaries must be backed by a clear label.

### 14.2 Rules

- Every interactive control must be keyboard-reachable. Base UI primitives already handle focus trapping, roving focus, and ARIA attributes. Never replace `Button` with `<div onClick>`.
- Every input has a connected `<Label>`/`<FieldLabel>` (`htmlFor`/`id`).
- Errors: set `aria-invalid` and show a text message (`FieldError`), not color alone.
- Icon-only: `aria-label` on the button. Decorative icons need no label.
- Don't rely on color alone (especially with the single-hue lime chart palette).
- Set the document `lang` to the content language: `lang="en"`.

---

## 15. Workflow & Code Rules

### 15.1 Adding components

Run from the repo root, targeting the **UI package**:

```bash
pnpm dlx shadcn@latest add <component> -c packages/ui/components
```

Files are created in `packages/ui/components/src/` (`components/`, `hooks/`, `lib/`) with the `base-nova` style, Tabler icons, and the menu transforms (default/subtle) defined in `components.json`.

> ⚠️ **Don't use `-c apps/native/console`** (the template README suggests it). With that target, registry hooks such as `use-mobile` land in `apps/native/console/src/hooks/`, and the shared component imports them via the app-only alias `@/hooks/...`. That makes `@kemxtri/ui` depend on the app and breaks its typecheck. Targeting `packages/ui/components` keeps every file and import inside `@kemxtri/ui/*`.

### 15.1a Adding blocks

Blocks (for example `dashboard-01`) are added **from the app path**, so their page-level components land in the app while primitives stay in `packages/ui/components`:

```bash
cd apps/native/console
npx shadcn@latest add <block>
```

- **Answer No to every overwrite prompt** (never pass `--overwrite`). The registry copies of existing primitives differ only in `"use client"` directives and, for `sidebar`, an app-only `@/hooks/use-mobile` import that would break `@kemxtri/ui`.
- Repoint any `@/hooks/use-mobile` import in the new app components to `@kemxtri/ui/hooks/use-mobile`, and delete the duplicate hook the CLI creates in `apps/native/console/src/hooks/`.
- The CLI adds the block's dependencies to the app's `package.json`. Keep only the ones the app imports directly; dependencies of new primitives (for example `sonner`, `next-themes` for `sonner.tsx`) belong in `packages/ui/components/package.json`.
- Non-Next.js apps don't receive the block's `page.tsx`. Recreate its layout as TanStack Router routes (see `apps/native/console/src/routes/__root.tsx`).
- Treat a block's sample components as a starting point, not as code to keep. In KEMXTRI Console, `dashboard-01`'s `section-cards`, `chart-area-interactive`, `data-table`, `nav-documents`, `nav-secondary` and `data.json` were replaced by live-data components in `src/features/dashboard/` and `src/features/projects/`. Only the shell remains (`app-sidebar`, `nav-main`, `site-header`), rewritten for router links and the custom title bar.

### 15.2 Using components

```tsx
import { Button } from "@kemxtri/ui/components/button"
import { cn } from "@kemxtri/ui/lib/utils"
```

### 15.3 Class-writing rules

- Always combine classes with `cn()`. Class order is sorted automatically by `prettier-plugin-tailwindcss` (`pnpm format`).
- New variant → add it to the component's `cva`, don't create a duplicate component.
- Per-use overrides via `className` are fine for **layout** (margin, width, grid). For **color, radius, and size**, use variants/tokens.
- Avoid arbitrary values (`h-[37px]`, `text-[#333]`) unless they are listed in this document.
- Custom components must use `data-slot` and the state recipes in [§10](#10-states--interaction).

### 15.4 Changing the preset

Every token in this document derives from the preset. To explore or change it:

```bash
# Inspect a preset
pnpm dlx shadcn@latest preset decode b3QwSmxns

# Check which preset the project currently uses
pnpm dlx shadcn@latest preset resolve -c apps/native/console

# Apply another preset's colors (base color, theme, charts)
pnpm dlx shadcn@latest apply <preset-code> --only theme -c apps/native/console
```

- **Use `--only theme`** when the new preset differs only in colors (compare the two `preset decode` outputs). It rewrites the `:root`/`.dark` tokens in `globals.css` and `baseColor` in the target's `components.json`, and nothing else.
- A full apply (no `--only`) **re-installs and overwrites the components, adding every registry component** and resets `--font-heading` to the body font. Do it only when the style, radius, icons, or menus change, then review the whole diff and undo what the CLI gets wrong in this monorepo (the same clean-up as for blocks, [§15.1a](#151a-adding-blocks)):
  - restore `--font-heading: 'Bricolage Grotesque Variable', sans-serif`;
  - in `sidebar.tsx`, point `useIsMobile` back at `@kemxtri/ui/hooks/use-mobile`;
  - discard the `"use client"` lines it adds to or drops from components (Vite ignores them);
  - delete the copies it writes to `apps/native/console/src/hooks/` and `src/lib/` (`utils.ts`, `highlighter.tsx`), and the components (with their dependencies) that nothing imports;
  - revert the UI dependencies it adds to `apps/native/console/package.json` and `pnpm-lock.yaml` (they belong to `packages/ui/components`), and move the versions it writes into `package.json` to the `catalog:` in `pnpm-workspace.yaml`.

  The last full apply (`b3QwSmxns`, shadcn 4.23.0) changed nothing else in the components, and added `html { @apply font-sans; }` to the base layer.

- The CLI updates only the target's `components.json`. Set the same `baseColor` in all three (`packages/ui/components`, `apps/native/console`, `apps/web/main`), drop the empty `"registries": {}` it adds, and check that `preset resolve` returns the new code for each.
- Search for raw `var(--primary)` and `text-primary` outside `packages/ui/components` and check them in both themes (the launch screen, selected states, drop zones).

After changing the preset, **update DESIGN.md** (tables in §2, §3, §4, §6) and re-check contrast in §14. The hex and contrast values in this document were computed from `globals.css` (OKLCH → sRGB, WCAG 2.x luminance).

### 15.5 Adding a new token

1. Add the variable to both `:root` **and** `.dark` (`--success`, `--success-foreground`).
2. Map it in `@theme inline` (`--color-success: var(--success)`).
3. Document it in §3 along with its contrast ratio.

---

## 16. New UI Checklist

- [ ] Uses only semantic tokens; no raw colors or hex.
- [ ] Every `bg-X` is paired with `text-X-foreground`.
- [ ] Controls in the same row share one size (default `h-8`).
- [ ] At most one `default` Button per action group.
- [ ] Radius follows the hierarchy: container `xl` → control `lg` → item `md`.
- [ ] Cards/panels are flat (`ring-1 ring-foreground/10`); shadows only on floating layers.
- [ ] Icons from Tabler, sized by component defaults, `data-icon` on buttons with text.
- [ ] Focus visible, invalid, and disabled states use the §10 recipes.
- [ ] Secondary text is not placed on `muted` backgrounds (contrast).
- [ ] UI copy is in English, sentence case.
- [ ] Checked in both light **and** dark mode.
- [ ] Fully operable by keyboard; icon buttons have an `aria-label`.
- [ ] Layout checked at 375px, 768px, and 1280px.
