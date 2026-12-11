---
version: alpha
name: "GRIP ZERO"
description: "Dark-mode extreme driving recovery & telemetry cockpit UI mapped onto WeftTheme and :weft-designsystem:montage."
colors:
  primary: "#0369A1"
  on-primary: "#FFFFFF"
  secondary: "#1D4ED8"
  on-secondary: "#FFFFFF"
  background: "#0B1120"
  on-background: "#F1F5F9"
  surface: "#131C31"
  on-surface: "#F1F5F9"
  surface-variant: "#1E293B"
  on-surface-variant: "#94A3B8"
  outline: "#334155"
  error: "#DC2626"
  on-error: "#FFFFFF"
  success: "#15803D"
  on-success: "#FFFFFF"
  disabled-container: "#1E293B"
  on-disabled: "#94A3B8"
typography:
  display:
    fontFamily: "system-ui, sans-serif"
    fontSize: 32px
    fontWeight: 700
    lineHeight: 40px
    letterSpacing: -0.5px
  headline:
    fontFamily: "system-ui, sans-serif"
    fontSize: 24px
    fontWeight: 700
    lineHeight: 32px
    letterSpacing: -0.25px
  title:
    fontFamily: "system-ui, sans-serif"
    fontSize: 18px
    fontWeight: 700
    lineHeight: 26px
    letterSpacing: 0px
  body:
    fontFamily: "system-ui, sans-serif"
    fontSize: 16px
    fontWeight: 400
    lineHeight: 24px
    letterSpacing: 0px
  body-numeric:
    fontFamily: "system-ui, sans-serif"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: 0px
    fontFeature: "tnum"
  label:
    fontFamily: "system-ui, sans-serif"
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0px
  caption:
    fontFamily: "system-ui, sans-serif"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0px
rounded:
  small: 4px
  medium: 8px
  large: 16px
  pill: 999px
spacing:
  xxs: 2px
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  xxl: 32px
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.medium}"
    padding: "{spacing.md}"
  button-secondary:
    backgroundColor: "{colors.secondary}"
    textColor: "{colors.on-secondary}"
    typography: "{typography.label}"
    rounded: "{rounded.medium}"
    padding: "{spacing.md}"
  button-text:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.label}"
    rounded: "{rounded.small}"
    padding: "{spacing.sm}"
  card:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.large}"
    padding: "{spacing.lg}"
  field:
    backgroundColor: "{colors.surface-variant}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.medium}"
    padding: "{spacing.md}"
  top-bar:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.title}"
    padding: "{spacing.lg}"
    height: 56px
  bottom-cta:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.medium}"
    padding: "{spacing.lg}"
    height: 48px
  snackbar:
    backgroundColor: "{colors.on-surface}"
    textColor: "{colors.surface}"
    typography: "{typography.body}"
    rounded: "{rounded.medium}"
    padding: "{spacing.md}"
  dialog:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.large}"
    padding: "{spacing.xl}"
  sheet:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.large}"
    padding: "{spacing.xl}"
  divider:
    backgroundColor: "{colors.outline}"
    height: 1px
  status-chip:
    backgroundColor: "{colors.success}"
    textColor: "{colors.on-success}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "{spacing.xs}"
  hazard-chip:
    backgroundColor: "{colors.error}"
    textColor: "{colors.on-error}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    padding: "{spacing.xs}"
  sub-label:
    backgroundColor: "{colors.background}"
    textColor: "{colors.on-surface-variant}"
    typography: "{typography.caption}"
    padding: "{spacing.xs}"
  base-frame:
    backgroundColor: "{colors.background}"
    textColor: "{colors.on-background}"
    typography: "{typography.body}"
    padding: "{spacing.lg}"
  control-disabled:
    backgroundColor: "{colors.disabled-container}"
    textColor: "{colors.on-disabled}"
    typography: "{typography.label}"
    rounded: "{rounded.medium}"
    padding: "{spacing.md}"
---

# GRIP ZERO Design Spec

## Overview

GRIP ZERO is a precision winter-alpine motorsport and vehicle-recovery simulator built on Weft (`:weft-designsystem:montage`). The visual personality is **clinical, high-contrast, and calm under pressure**: dark night-cockpit surfaces frame the 3D road viewport without glare while keeping grip, slip, gear, and pedal states readable in a split second.

The app uses explicit **dark mode** (`WeftThemeProvider(isDarkTheme = true)`), matching every colour documented in this file.

## Colors

All colour values mirror `:weft-designsystem:montage` dark mode and are read exclusively via `LocalWeftTheme.current.colors` (never hardcoded in Compose screens):

- Alpine Ice Blue — `primary`: primary start actions, active gear highlights, selected stage chips.
- Crisp White — `onPrimary`: labels and icons on `primary` surfaces.
- Deep Glacier Blue — `secondary`: secondary actions and camera/mode toggles.
- Crisp White — `onSecondary`: labels on `secondary` surfaces.
- Midnight Slate — `background`: root screen canvas behind stage lists and cockpit overlays.
- Frost White — `onBackground`: primary copy painted directly on `background`.
- Cockpit Slate — `surface`: stage cards, telemetry panels, top bars, dialogs, and sheets.
- Frost White — `onSurface`: primary text and numbers on `surface`.
- Elevated Asphalt — `surfaceVariant`: nested telemetry tiles, pedal tracks, and physics guides inside cards.
- Cool Steel — `onSurfaceVariant`: secondary metadata, vehicle specs, and subtitles.
- Steel Border — `outline`: 1px dividers and card strokes.
- Hazard Crimson — `error`: wheel lockup, spinout, obstacle collision, and severe skid alerts.
- Pure White — `onError`: text on `error` badges.
- Recovery Green — `success`: safe grip state, 3-star clears, and escape-zone indicators.
- Pure White — `onSuccess`: text on `success` chips.
- Muted Slate — `disabledContainer`: locked stage controls and unavailable buttons.
- Dim Steel — `onDisabled`: labels on disabled controls.

Contrast rules: body text maintains at least 4.5:1 against its surface, large headings and icons at least 3:1, and `onPrimary` is never painted directly on `background`.

## Typography

GRIP ZERO uses the six `WeftTypography` / `WeftTextRole` roles on `LocalWeftTheme.current.typography`:

- `Display` (`display`): hero mastery title on the Stage Hub (at most one per screen).
- `Headline` (`headline`): section headings and clear/accident dialog headers.
- `Title` (`title`): top bar titles, stage card names, and cockpit dialog titles.
- `Body` (`body`): physics briefings, driving tips, and recovery explanations.
- `Label` (`label`): gear indicators, pedal labels, chips, and action buttons.
- `Caption` (`caption`): drivetrain specs, best times, and telemetry footnotes.

Speed (`km/h`), RPM, elapsed time (`00.00s`), slip angles, and star totals use `WeftTextRole.Amount` (`fontFeature: "tnum"` in `body-numeric`) so digits never jitter horizontally during real-time 60fps updates.

## Layout

All spacing uses the 4dp grid via `LocalWeftTheme.current.spacing` (`1dp -> 1px` in YAML):

- `xxs` (`2px`): hairline separation inside segmented telemetry strips.
- `xs` (`4px`): icon-to-label gap and compact star badges.
- `sm` (`8px`): related telemetry row spacing and compact control padding.
- `md` (`12px`): gap between stage cards and default pedal/shifter spacing.
- `lg` (`16px`): screen horizontal gutter and standard card padding.
- `xl` (`24px`): section breaks and modal sheet/dialog padding.
- `xxl` (`32px`): major hero separation.

## Elevation & Depth

`WeftTheme` provides no elevation or shadow token. Depth is expressed strictly via `background` -> `surface` -> `surfaceVariant` contrast and `outline` strokes, capped at two container nesting levels (`surface` containing `surfaceVariant`).

## Shapes

- `small` (`4px`): telemetry badges, drivetrain tags, and compact inline indicators.
- `medium` (`8px`): buttons, pedal pads, gear buttons, and filter chips.
- `large` (`16px`): stage cards, briefing sheets, and result dialogs.
- `pill` (`999px`): status pills, steering center marker, and segmented tracks.

## Components

- **Primary CTA**: placed in `WeftScaffold(bottomBar = ...)` or clear dialog primary action using `WeftButton(variant = WeftButtonVariant.Primary)`.
- **Floating HUD Controls**: `WeftButton(variant = WeftButtonVariant.Glass)` for pause, camera toggle, and quick restart over the full-bleed 3D `WeftGameView`.
- **Transient Confirmation**: `WeftSnackbarHost` wired into `WeftScaffold(snackbarHost = ...)`.
- **Stage List & Filtering**: `WeftCard` rows with `WeftChip` filter pills and `WeftListItem` physics guide rows inside one root `LazyColumn`.
- **Interruptions**: `WeftDialog` for pause and stage clear/accident results; `WeftBottomSheet` for pre-stage driving briefing.
- **Error & Hazard States**: always use `error` / `onError` semantic roles (`LOCK!`, `SPIN!`, accident diagnostics) rather than neutral surfaces.

## Do's and Don'ts

- Keep one vertical scroll container per screen (`LazyColumn` or `Modifier.verticalScroll(rememberScrollState())`).
- Never nest a card inside a card beyond `surface` -> `surfaceVariant`.
- Never write literal hex colours, corner radii, or `dp` spacing values in feature screen code; always read `LocalWeftTheme.current`.
- Preview every concrete `@Composable` with deterministic fake state (`@Preview @Composable`), or use function-level `@Suppress("WEFT_MISSING_COMPOSE_PREVIEW")` with `// WEFT_MISSING_COMPOSE_PREVIEW: <reason>` only for platform adapters.
- Never install a second design system or second `WeftGameEngine`; never import `run.thespot.montage.*`, `androidx.compose.material*`, or `org.jetbrains.compose.material*` directly in app or feature modules.
- Keep `WeftNavTransitions` defaults in `WeftNavHost`.
