---
name: KEMXTRI Studio
description: Offline wristband production workbench — quiet, precise, ledger-like.
colors:
  ledger-lime: "oklch(0.841 0.238 128.85)"
  ledger-lime-deep: "oklch(0.405 0.101 131.063)"
  paper: "oklch(1 0 0)"
  ink: "oklch(0.141 0.005 285.823)"
  graphite: "oklch(0.21 0.006 285.885)"
  tint: "oklch(0.967 0.001 286.375)"
  muted-ink: "oklch(0.552 0.016 285.938)"
  line: "oklch(0.92 0.004 286.32)"
  danger: "oklch(0.577 0.245 27.325)"
  sidebar-paper: "oklch(0.985 0 0)"
  chart-1: "oklch(0.897 0.196 126.665)"
  chart-2: "oklch(0.768 0.233 130.85)"
  chart-3: "oklch(0.648 0.2 131.684)"
  chart-4: "oklch(0.532 0.157 131.589)"
  chart-5: "oklch(0.453 0.124 130.933)"
typography:
  display:
    fontFamily: "Bricolage Grotesque Variable, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "Bricolage Grotesque Variable, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 500
    lineHeight: 1.3
  title:
    fontFamily: "Bricolage Grotesque Variable, sans-serif"
    fontSize: "1rem"
    fontWeight: 500
    lineHeight: 1.4
  body:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.43
  label:
    fontFamily: "Geist Variable, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.33
  mono:
    fontFamily: "Geist Mono Variable, monospace"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.43
rounded:
  sm: "6px"
  md: "8px"
  lg: "10px"
  xl: "14px"
  2xl: "20px"
  3xl: "22px"
  4xl: "26px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
components:
  button-primary:
    backgroundColor: "{colors.ledger-lime}"
    textColor: "{colors.ledger-lime-deep}"
    rounded: "{rounded.lg}"
    padding: "0px 10px"
    height: "32px"
  button-primary-hover:
    backgroundColor: "color-mix(in oklch, {colors.ledger-lime} 80%, transparent)"
  button-outline:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "0px 10px"
    height: "32px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    height: "32px"
  button-destructive:
    backgroundColor: "color-mix(in oklch, {colors.danger} 10%, transparent)"
    textColor: "{colors.danger}"
    rounded: "{rounded.lg}"
    height: "32px"
  input:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "4px 10px"
    height: "32px"
  card:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.xl}"
    padding: "16px"
  nav-item:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px"
  nav-item-active:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "8px"
---

# Design System: KEMXTRI Studio

## Overview

**Creative North Star: "The Print Room Ledger"**

KEMXTRI Studio is the internal print-room workbench where every
wristband, code, and sheet is accounted for. The interface behaves
like a ledger: calm, tabular, and exact. Nothing is decorative
unless it carries information — density serves repeated expert
use, and every number on screen can be traced back to a run,
a row, or a code in the local registry.

The voice is quiet precision. Surfaces stay flat and tonal,
controls are small and direct, and the single lime accent is
reserved for action and generated output. The system is
bilingual (English by default, Indonesian at full parity),
including backend messages and number formats, so copy is
written once per key and never as inline literals.

**Key Characteristics:**

- Flat by default: tonal layering and hairline rings carry depth; shadows belong only to floating layers.
- One accent (Ledger Lime) marks primary action, selection, and generated data — never decoration.
- Paper & Ink zinc neutrals in both themes; the dark theme inverts the same scale rather than inventing new hues.
- Dense but calm: 32px controls, 14px UI text, tabular figures for counts and codes.
- Bilingual at full parity: every string exists in English and Indonesian with checked key parity.

## Colors

A restrained zinc paper-and-ink system with a single lime accent
carried through charts. Frontmatter values are the light theme;
dark counterparts are listed where they differ.

### Primary

- **Ledger Lime** (oklch(0.841 0.238 128.85)): primary buttons, active selection, and the first chart series. Dark theme primary is oklch(0.768 0.233 130.85).
- **Ledger Lime Ink** (oklch(0.405 0.101 131.063)): text on lime surfaces in light mode; dark-mode primary-foreground is oklch(0.274 0.072 132.109).
- **Chart ramp** (oklch(0.897 0.196 126.665) → oklch(0.453 0.124 130.933)): five lime steps from lightest (chart-1) to deepest (chart-5), shared hue with primary; the dashboard chart series uses chart-1.

### Neutral

- **Paper** (oklch(1 0 0)): page and card background in light mode. Dark background is oklch(0.141 0.005 285.823).
- **Ink** (oklch(0.141 0.005 285.823)): primary text in light mode; dark foreground is oklch(0.985 0 0).
- **Graphite** (oklch(0.21 0.006 285.885)): dark-mode card and sidebar surface.
- **Sidebar Paper** (oklch(0.985 0 0)): light-mode sidebar tint, a whisper away from Paper. Dark sidebar is Graphite.
- **Tint** (oklch(0.967 0.001 286.375)): muted fills, secondary buttons, hover surfaces. Dark muted is oklch(0.274 0.006 286.033).
- **Muted Ink** (oklch(0.552 0.016 285.938)): secondary text, descriptions, placeholders. Dark muted-foreground is oklch(0.705 0.015 286.067).
- **Line** (oklch(0.92 0.004 286.32)): borders and input strokes. Dark border is white at 10% alpha.
- **Danger** (oklch(0.577 0.245 27.325)): destructive actions and validation rings; dark danger is oklch(0.704 0.191 22.216).

### Named Rules

**The One Voice Rule.** Ledger Lime is ink, not paint: it appears only where action, selection, or generated output needs marking. If everything is lime, nothing is.

## Typography

**Display Font:** Bricolage Grotesque Variable (with sans-serif fallback)
**Body Font:** Geist Variable (with sans-serif fallback)
**Label/Mono Font:** Geist Mono Variable (with monospace fallback) for paths, codes, and figures

**Character:** Bricolage gives headings a grotesque, slightly quirky editorial snap; Geist keeps the working surface neutral and legible at small sizes. The pairing reads as an instrument panel with a humanist edge, never as marketing type.

### Hierarchy

- **Display** (600, 1.5rem, line-height 1.2, tracking -0.025em): page titles in the content header.
- **Headline** (500, 1.125rem, line-height 1.3): section headings inside a page.
- **Title** (500, 1rem, line-height 1.4): card titles.
- **Body** (400, 0.875rem, line-height 1.43): default UI copy, tables, dialogs, and form labels.
- **Label** (500, 0.75rem, line-height 1.33): sidebar group labels, badges, and captions.

### Named Rules

**The Two-Voice Rule.** Bricolage speaks only for headings; Geist speaks for everything the operator reads, enters, or verifies. Data that must align (counts, codes, paths) uses Geist Mono.

## Layout

A frameless desktop window (minimum 1024 × 680) with an inset
shell: a 288px sidebar on the left and the page inset panel
beside it under a 48px header. The sidebar collapses to an icon
rail (clicking the mark expands it again) and becomes a sheet
overlay on narrow windows. The page area scrolls as one column;
header and sidebar stay fixed. Content rhythm is 16px padding
and gaps on small windows, 24px on large ones, with dashboard
cards as container-query units. No visible scrollbars anywhere —
scrolling is wheel, touchpad, keyboard, and drag-selection only.

## Elevation & Depth

Flat by default. Resting surfaces — cards, panels, sidebar — are
separated by tonal steps and a 1px hairline ring (`ring-1` at
10% foreground), never by shadow. Shadows are reserved for
things that float above the page (popovers, dropdowns:
`shadow-md`) and for the inset page panel's structural lift
(`shadow-sm`).

### Named Rules

**The Flat-By-Default Rule.** A resting surface carries no shadow. Elevation appears only as a response to floating (menus, popovers, dialogs) or focus.

## Shapes

Gently curved, consistently small radii from the 10px base
(`--radius`): controls at 10px (lg), menu rows at 8px (md),
cards at 14px (xl), and dialog-class containers up to 20px (2xl).
Cards are outlined by a hairline ring instead of a border-plus-
shadow stack. Scrollbars are hidden; the canvas color behind
the window is the sidebar tint so overscroll never flashes
black or white.

## Components

### Buttons

Quietly precise: compact 32px height, 10px inline padding,
medium-weight 14px label, 16px icons, and a 1px press
translation on active. Radius is 10px at default size, capped
smaller at xs/sm. Focus is a 3px ring at 50% ring color;
disabled buttons drop to 50% opacity with pointer events off.

- **Primary:** Ledger Lime fill with deep lime ink text; hover deepens to 80% lime.
- **Outline:** Paper fill (translucent input fill in dark), hairline border, muted hover.
- **Ghost:** transparent until hover/active muted fill; the header and sidebar default.
- **Destructive:** danger at 10% fill with danger text, deepening on hover, with matching focus ring.

### Cards / Containers

Flat tonal slabs, 14px radius, 16px internal spacing (12px in
the small size), separated by a 1px ring at 10% foreground —
never a shadow at rest. Headers stack title over muted
description with actions pinned right; footers switch to a
muted 50% fill behind a top border.

### Inputs / Fields

32px tall, 10px radius, transparent fill with a hairline input
stroke (15% white in dark). Focus shifts the border to the ring
color with a 3px 50% ring; invalid adds the same treatment in
danger. Placeholder text uses muted ink. Field errors render
below the control in danger text.

### Navigation

Sidebar menu rows are 32px-class buttons at 8px radius with
16px icons and 14px labels; hover and active states use the
sidebar accent fill, active text turns medium weight. Collapsed
to icons, labels hide and tooltips name each destination. The
sidebar header carries the wordmark (expanding the rail when
collapsed); the footer profile button opens Settings/Help.

### Dashboard Chart Card

The signature surface: a flat card whose header pins a
segmented time-range toggle (90/30/7 days) to the right —
collapsing to a Select under a 768px container width. The
single area series uses a natural curve, a 2px chart-1 stroke,
and a lime gradient fill (60% → 5% alpha), with no Y axis;
values live in the dot-indicator tooltip. A screen-reader-only
table mirrors every plotted day.

## Do's and Don'ts

### Do:

- **Do** build every color from the token set above (light values in frontmatter, dark counterparts in the Colors section) — no one-off hex values in components.
- **Do** keep surfaces flat: hairline ring plus tonal step at rest; shadow only for floating layers.
- **Do** reserve Ledger Lime for primary action, selection, and generated data.
- **Do** write every user-facing string as an en/id key pair; backend messages travel as keys with slot values.
- **Do** keep controls at 32px height with 10px radius and 16px icons for consistent density.
- **Do** hide scrollbars and overscroll in the desktop window; content still scrolls by wheel, touchpad, and keyboard.

### Don't:

- **Don't** introduce a second accent hue or gradient text; emphasis comes from weight, size, or the lime itself.
- **Don't** put a shadow under a resting card or panel — that is the flat-by-default line.
- **Don't** round cards beyond 14px or controls beyond 10px; pills are for badges and small controls only.
- **Don't** use monospace for decoration — Geist Mono is for codes, paths, and aligned figures only.
- **Don't** add visible scrollbars or elastic overscroll to the desktop window.
- **Don't** hardcode copy in components; a string without an en/id key pair does not ship.
