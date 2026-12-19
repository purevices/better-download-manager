# Design Language and Motion for a Monochrome, iOS-Style Download Manager on Windows

Research date: 2026-12-19. Specific values marked "recommended" in the Inferences subsections are my design proposals. They are derived from the cited sources but are not quoted from them. Every claim in the Cited Findings subsections has a source.

## 1. What defines Apple's current design language (Liquid Glass in iOS 26 and macOS Tahoe, and the iOS 27 refinements), and how can it be adapted to Windows in strict monochrome?

### Takeaway
Liquid Glass is a navigation-layer material. It is defined by lensing (bending light rather than only blurring it), specular highlights, adaptive light/dark behaviour, concentric rounded corners and fluid morphing between controls. Apple's own rule is that glass belongs on floating controls and never on content such as tables. iOS 27 (WWDC, June 2026) responded to a year of legibility criticism. It improved diffusion, added darkened edges, brightened specular highlights, added a uniform scroll-edge toolbar, and gave users a slider from clear to fully tinted. A tasteful Windows adaptation therefore uses glass only for floating chrome (toolbar, sheets, mini-widget, tray popup), keeps the download table opaque, and leans toward the "frosted/tinted" end of the slider.

### Cited Findings
**Liquid Glass fundamentals (WWDC25, "Meet Liquid Glass")**
- Liquid Glass is defined mainly by lensing: "this new set of materials dynamically bends, shapes, and concentrates light in real time," which gives definition against the background while keeping controls "ultra lightweight." — [Apple WWDC25 Meet Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/)
- Specular highlights respond to geometry and move during interactions. In some cases the lighting responds to device motion. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Adaptivity: small elements such as tab bars flip between light and dark based on the background. Large elements such as menus and sidebars adapt but do not flip, because "their surface area is too big and transitions like these would be distracting." — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Shadow opacity adapts. It increases over text and decreases over solid light backgrounds. Larger glass casts "deeper, richer shadows." — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Tint should be used only "to bring emphasis to primary elements and actions… Avoid tinting all your elements." Color belongs in the content layer. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- There are two variants, Regular and Clear, and "they should never be mixed." Clear needs a dimming layer and suits only media-rich backgrounds with bold, bright content on top. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Concentricity: "Glass controls nest perfectly into the rounded corners of windows, maintaining concentricity throughout the UI." — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Motion: glass "responds to interaction by instantly flexing and energizing with light" with "gel-like flexibility." Elements "lift up into Liquid Glass temporarily" on touch so "the resting state stay[s] visually quiet." Controls morph between contexts. Glass objects "materialize in and out by gradually modulating the light bending and lensing" rather than simply fading. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- "Always avoid glass on glass." Glass is "best reserved for the navigation layer that floats above the content." Making a table view glass "would make it compete with other elements and muddy the hierarchy." — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Legibility tools: scroll edge effects dissolve content under glass, with a "hard style" for pinned accessory views. Reduced Transparency makes glass "frostier." Increased Contrast makes elements "predominantly black or white" with contrasting borders. Reduced Motion "disables any elastic properties." — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)

**Criticism (iOS 26)**
- NN/g (Raluca Budiu, Oct 10 2025) made these criticisms of iOS 26:
  - Transparency lowered legibility. In Mail, text over text became "an illegible mess."
  - There was unnecessary animation, such as tabs wiggling and dots morphing into a search bar. "Motion for motion's sake is not usability."
  - Tap targets became crowded.
  - Adaptive controls moved or disappeared, so users lost predictability.
  - Overall, "Apple is prioritizing spectacle over usability."
  — [NN/g: Liquid Glass Is Cracked](https://www.nngroup.com/articles/liquid-glass/)

**iOS 27 refinements (WWDC 2026)**
- Apple tuned the material to "diffuse complex content better." A darkened edge now surrounds glass elements and specular highlights are brighter, "adding depth and visual separation." — [MacRumors, June 10 2026](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27/)
- A new Settings slider moves Liquid Glass from "ultra clear" to "fully tinted," replacing a simple on/off choice. — [MacRumors](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27/); [Neowin](https://www.neowin.net/news/apple-finally-brings-the-slider-for-liquid-glass-and-many-other-changes/); [TweakTown](https://www.tweaktown.com/news/112090/apple-is-adding-a-liquid-glass-slider-in-ios-27-after-a-year-of-user-complaints-about-readability/index.html)
  - Conflict: some coverage says the slider was not shown at WWDC and arrived later in a beta. The exact reveal timing is unclear.
- When content scrolls under floating bars, a uniform toolbar now appears across the top to keep text legible. This is automatic for standard toolbars. — [MacRumors](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27/)
- Liquid Glass adapts to Reduce Transparency and Increase Contrast. Existing apps get the improvements without recompiling. Icons are sharper, and Icon Composer supports multi-layer glass. macOS 27 brings further sidebar refinements and window corner-radius updates. — [MacRumors](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27/); [SiliconANGLE](https://siliconangle.com/2026/06/08/apple-refines-liquid-glass-design-expands-child-safety-tools-wwdc/)
- An earlier iOS 26.x update, about two months after launch, let users reduce or disable Liquid Glass transparency for legibility. — [WebProNews summary](https://www.webpronews.com/apples-ios-26-liquid-glass-design-draws-usability-critique-from-experts) (secondary source)

**Windows materials (for adaptation)**
- Windows 11 has three materials:
  - Acrylic is semi-transparent frosted glass, "used only for transient, light-dismiss surfaces such as flyouts and context menus."
  - Mica is an opaque Windows 11 material "subtly tinted with the user's desktop background color." It has built-in active and inactive window states.
  - Smoke is always translucent black and dims everything beneath a modal.
  — [Microsoft Learn: Materials](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/materials)

### Inferences
- **What to borrow from Apple.** Take the hierarchy (content stays opaque, chrome floats), concentric radii, light-edge specular rims, morphing controls and spring motion. Do not copy refraction literally. A Windows app (Electron/Tauri/WinUI) cannot cheaply reproduce real lensing. A frosted blur plus a 1px inner highlight plus a darkened outer edge (the iOS 27 recipe) reads as "Liquid Glass" in monochrome.
- **Mica conflicts with strict monochrome.** Mica tints with the desktop wallpaper colour, which would break a black-and-white palette. For the main window background, use a solid near-black (or allow "Mica" only as an opt-in). Use Acrylic-like blur only for flyouts, menus, the Add-download sheet, the tray popup and the floating mini-widget. This matches Microsoft's own usage rule.
- **Recommended glass recipe (dark theme, web/CSS terms):**
  - Background: `rgba(28,28,30,0.72)`.
  - Blur: `backdrop-filter: blur(24px) saturate(140%)`. Saturation does almost nothing in monochrome, so 100–120% is fine.
  - Edges: an inner top highlight `inset 0 1px 0 rgba(255,255,255,0.08)`, a 1px border `rgba(255,255,255,0.10)`, and an outer dark edge/shadow `0 0 0 1px rgba(0,0,0,0.6), 0 12px 40px rgba(0,0,0,0.5)`.
  - Blur radius: 20–32px for sheets and popovers, 12–16px for small pills. The values are a proposal. Apple does not publish blur radii.
- **Offer a user "Glass" slider** (Clear ↔ Frosted ↔ Solid), mirroring iOS 27. Default it to "Frosted," given the legibility criticism. Auto-switch to Solid when Windows "Transparency effects" is off or battery saver is on.
- **Concentric radii (recommended).**
  - Windows 11 windows have about 8px corners. Inside them: toolbar pill 8–10px, buttons 8px, table row hover 6px, chips 6px.
  - The Add sheet is 16px with 12px inner cards (outer radius = inner radius + padding).
  - Fully rounded (capsule) shapes for the primary "Add download" button, the speed-mode pill and the floating mini-progress widget give the most "iOS 26/27" signal.
- **Typography (recommended).**
  - *Inter / Inter Display:* SF-like metrics, tabular-nums support, SIL OFL licence. Linear uses Inter Display for headings and Inter for body ([Linear](https://linear.app/now/how-we-redesigned-the-linear-ui)).
  - *Geist Sans + Geist Mono:* Vercel's typeface. Geist Mono suits speeds and sizes.
  - *Segoe UI Variable:* native to Windows 11 but has no Windows 10 guarantee.
  - *SF Pro:* do not ship it. Its licence is understood to restrict use to Apple platforms; verify before considering it.
  - Suggested scale: 11/12 (captions, status bar), 13 (table body), 14 (detail panel), 15/600 (section titles), 20–22/600 Display (sheet titles). Tracking: -0.01em at ≥15px, +0.01em at ≤11px. Always use `font-variant-numeric: tabular-nums` for numbers.

### Gaps
- No official Apple documentation was retrieved for iOS 27 motion changes. Coverage found only material, legibility, slider and icon changes. It is unclear whether iOS 27 changed default spring presets; I found no evidence that it did.
- The exact date the iOS 27 transparency slider was revealed conflicts between sources.
- Apple does not publish blur radii, opacity values or specular parameters for Liquid Glass. All numeric glass values above are proposals.
- The SF Pro licence terms were not verified in this session.

## 2. Apple's motion principles and spring parameters (with conversion for web Motion and Windows Composition)

### Takeaway
Apple's motion model is built on springs described by two designer-friendly numbers: perceptual duration and bounce. These are the modern replacements for response and dampingFraction. Use bounce 0 by default, add bounce only when a gesture carries momentum, and keep bounce below about 0.4 for UI. Springs are preferred because they preserve velocity when interrupted or retargeted. Conversion with mass = 1: stiffness = (2π/duration)², damping = 4π(1−bounce)/duration, and damping ratio = 1 − bounce.

### Cited Findings
**WWDC23 "Animate with springs"**
- Duration is "a perceptual duration that is chosen to be predictable." Bounce ranges from −1.0 to 1.0 (negative values flatten the curve). Do not wait for the settling duration for user-facing changes. — [WWDC23 Animate with springs](https://developer.apple.com/videos/play/wwdc2023/10158/)
- Springs are now SwiftUI's default animation. "When you're not sure, use a spring with bounce 0… the most versatile." — [WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)
- Bounce reference points:
  - About 0.15: "doesn't feel very bouncy yet, but the long tail feels a little more brisk."
  - About 0.3: "noticeable bounciness."
  - "Be cautious about using values higher than around 0.4… too exaggerated for a UI element."
  - Tune the duration first, then the bounce.
  — [WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)
- Retargeting: "a spring animation uses the velocity it had when it was retargeted as the initial velocity towards its new destination." Ease curves cannot represent initial velocity. — [WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)
- Examples from the talk: `.snappy`, `.snappy(duration: 0.4)`, `.snappy(extraBounce: 0.1)`, `.spring(duration: 0.6, bounce: 0.2)`, `UIView.animate(duration:bounce:)`, `CASpringAnimation(perceptualDuration:bounce:)`. — [WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)
- Conversion: mass = 1, stiffness = (2π ÷ duration)². For bounce < 0, damping = 4π ÷ (duration + 4π × bounce). — [WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)
  - Apple's doc example confirms the bounce ≥ 0 damping form as (1−bounce)·4π/duration: `Spring(duration: 0.5, bounce: 0.3)` gives (mass 1.0, stiffness 157.9, damping 17.6), and `Spring(mass:1, stiffness:100, damping:10)` gives (duration 0.63, bounce 0.5). — [Apple Spring docs](https://developer.apple.com/documentation/swiftui/spring.md)
- Preset descriptions:
  - `.smooth`: "predefined duration and no bounce."
  - `.snappy`: "small amount of bounce."
  - `.bouncy`: "higher amount of bounce."
  - Each preset is tunable with `(duration:extraBounce:)`.
  - `interactiveSpring` uses "a lower duration… for driving interactive animations."
  — [Apple Animation docs](https://developer.apple.com/documentation/swiftui/animation.md)
- `Animation.default` is reportedly `spring(response: 0.55, dampingFraction: 1.0)`. — [Apple docs via search snippet](https://developer.apple.com/documentation/swiftui/animation/default.md) (snippet only, not opened in full)

**WWDC18 "Designing Fluid Interfaces"**
- The goal is an interface that feels like "an extension of your mind." "People are really, really sensitive to latency." Gestures should be "fully redirectable." — [WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)
- Start with 100% damping. "If the gesture that's driving the motion itself has momentum, then you should reward that momentum with a little bit of overshoot." The Music app uses 100% damping for tap-to-open and 80% for swipe-to-dismiss. — [WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)
- Spatial consistency: "If something disappears one way, we expect it to emerge from where it came." Transitions should "grow from the initial state to the final state." — [WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)
- Momentum projection: use velocity plus the scroll deceleration rate to compute a projected endpoint, then snap to the nearest target. Hysteresis before a drag begins is "usually 10 points." Highlight on touch-down and let users cancel by dragging off. — [WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)
  - The commonly cited projection formula, `position + (velocity/1000)·rate/(1−rate)` with rate ≈ 0.998, is not shown in the transcript and needs verification.

**Web equivalents**
- Motion (motion.dev) spring options:
  - Time-based: `visualDuration` (seconds) plus `bounce` (default 0.25; 0 = critically damped; negative = overdamped).
  - Physics-based: `stiffness`/`damping`/`mass`. Setting any physics option overrides the time options.
  - `visualDuration` factors in velocity from an interrupted animation, while `duration` always starts from rest.
  — [Motion docs: spring](https://motion.dev/docs/spring)
- Emil Kowalski's guidance:
  - UI animations should usually be under 300ms, with ease-out for responsiveness.
  - Prefer interruptible CSS transitions over keyframes.
  - "Never animate keyboard initiated actions."
  - Animate only transform and opacity.
  - Use hardware-accelerated CSS/WAAPI when the main thread is busy.
  - Respect `prefers-reduced-motion`.
  — [Emil Kowalski: Great animations](https://emilkowal.ski/ui/great-animations)
- Rauno Freiberg's guidance:
  - High-frequency surfaces (command menus, context menus, app switcher) should not animate.
  - Animations must be interruptible.
  - Apply the input delta immediately.
  - Make an element's origin reflect its source.
  — [Rauno: Invisible details of interaction design](https://rauno.me/craft/interaction-design)
- Fluent 2 motion principles are Functional, Natural, Consistent and Appealing. Larger elements and longer distances get longer durations. Fluent 2 asks for a "no motion" setting. Its public page lists no numeric tokens. — [Fluent 2 Motion](https://fluent2.microsoft.design/motion)

### Inferences
- **Derived identities.** With mass = 1, damping ratio ζ = damping / (2√stiffness) = 1 − bounce, and SwiftUI's legacy `response` ≈ duration. So `spring(response: r, dampingFraction: z)` maps to `duration = r`, `bounce = 1 − z`.
- **Recommended spring tokens for the app**, computed with stiffness = (2π/d)² and damping = 4π(1−b)/d. Motion (motion.dev) users can paste `{type:"spring", visualDuration:d, bounce:b}` directly.

| Token | Use | duration (s) | bounce | stiffness | damping | ζ |
|---|---|---|---|---|---|---|
| `spring.micro` | hover/press, toggles, checkbox | 0.25 | 0 | 631.7 | 50.3 | 1.0 |
| `spring.snappy` | buttons, chips, menus open, row reorder | 0.30 | 0 | 438.6 | 41.9 | 1.0 |
| `spring.smooth` | layout changes, panel resize, list insert | 0.35 | 0 | 322.3 | 35.9 | 1.0 |
| `spring.sheet` | Add-download sheet / modal present | 0.45 | 0.12 | 194.9 | 24.6 | 0.88 |
| `spring.fling` | drag release, mini-widget snap to corner | 0.50 | 0.15 | 157.9 | 21.4 | 0.85 |
| `spring.progress` | progress bar target-chasing | 0.60 | 0 | 109.7 | 20.9 | 1.0 |

- **Restraint suits a "mature" look.** Keep bounce at 0 for anything the user did not throw, and at 0.10–0.15 maximum for sheets and drag releases. Never use 0.3 or higher. The user's "not cyberpunk, mature" brief fits Apple's "serious vs playful" axis, and this app sits on the serious side.
- **Easing fallbacks** where springs aren't available (CSS transitions):
  - `cubic-bezier(0.32, 0.72, 0, 1)`, an iOS-sheet-like curve widely used in web drawers (e.g., Vaul). This attribution is uncited.
  - `cubic-bezier(0.2, 0, 0, 1)` as a general "emphasized decelerate."
  - CSS `linear()` can also encode an actual spring curve (NumberFlow uses this; see section 4).
- **Windows Composition** (`SpringScalarNaturalMotionAnimation`/`SpringVector3NaturalMotionAnimation`) takes `DampingRatio` and `Period`. Map DampingRatio = 1 − bounce directly. Apple's duration is defined so that stiffness = (2π/duration)², meaning duration equals the undamped oscillation period. So if Composition's `Period` is also the undamped period, then Period ≈ duration. That last step is unverified: prototype it and compare it side by side against a web spring. See Gaps.

### Gaps
- Apple's docs retrieved here do not state the numeric defaults of `.smooth`, `.snappy` and `.bouncy`. They are commonly reported as duration 0.5 with bounce 0, 0.15 and 0.3 respectively, which matches the WWDC23 "small bounce" (0.15) and "large bounce" (0.3) examples, but this could not be confirmed from a primary source in this session.
- The WWDC23 transcript as fetched rendered the bounce ≥ 0 damping formula ambiguously. The correct form above is confirmed by Apple's numeric example.
- The exact unit semantics of Windows Composition's `Period` were not verified. Test empirically, or run springs in the web layer instead.
- Fluent 2's numeric duration and easing tokens were not on the public motion page fetched. They may exist in Fluent UI code tokens such as `durationNormal`, but that was not verified.

## 3. Monochrome dark UI: token scale, elevation through luminance, accent and status without colour, contrast, true black vs near-black

### Takeaway
Build a 10–12 step neutral scale with fixed semantic roles (bg, hover, active, border ×3, high-contrast, text secondary/primary), following Geist's structure. Create elevation by lifting surface luminance and adding a top-edge highlight, as Linear does, rather than with shadows. Use white as the only "accent": the primary button is a white capsule with black text. Encode status through shape, fill pattern, motion and iconography rather than hue, keeping at most one desaturated signal colour for errors.

### Cited Findings
- Geist gray scale roles, steps 100–1000:
  - 100: default background
  - 200: hover background
  - 300: active background
  - 400: default border
  - 500: hover border
  - 600: active border
  - 700: high-contrast background
  - 800: hover high-contrast background
  - 900: secondary text/icons
  - 1000: primary text/icons
  - Use gray-alpha only where the background should show through (overlays, shadows). Background-100 is the default, and Background-200 is for subtle differentiation.
  — [Vercel Geist Colors](https://vercel.com/geist/colors)
- Linear's redesign:
  - It generates themes from three variables (base, accent, contrast) in LCH because LCH is perceptually uniform, which "allowed us to deal with different elevations for our surfaces."
  - It reduced how much accent (blue) feeds into the palette, for a "more neutral and timeless appearance."
  - Text and neutral icons became lighter in dark mode for contrast.
  - Exploration was done "mostly with opacities of black and white."
  — [Linear: How we redesigned the Linear UI](https://linear.app/now/how-we-redesigned-the-linear-ui)
- Apple's Increased Contrast mode turns glass elements "predominantly black or white with a contrasting border," which validates pure monochrome as an accessible end-state. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Apple: tint only primary actions and "avoid tinting all your elements." — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- WCAG 2.x requires 4.5:1 contrast for normal text, 3:1 for large text and 3:1 for UI component boundaries and states (SC 1.4.3, 1.4.11). — [W3C Understanding 1.4.3](https://www.w3.org/WAI/WCAG21/Understanding/contrast-minimum.html); [W3C Understanding 1.4.11](https://www.w3.org/WAI/WCAG21/Understanding/non-text-contrast.html)

### Inferences
- **Recommended dark token scale** (hex, near-neutral; optionally add a −1 to −2 blue shift in OKLCH for a "cool" feel without visible colour):

| Token | Hex | Role |
|---|---|---|
| `bg.base` | `#0A0A0B` | window background (near-black, not #000) |
| `bg.sunken` | `#070708` | status bar / table header well |
| `surface.1` | `#111113` | table, detail panel |
| `surface.2` | `#18181B` | hover rows, cards inside the panel |
| `surface.3` | `#1F1F23` | selected row, active tab, input fields |
| `surface.4` | `#27272B` | popovers/menus (plus blur) |
| `border.subtle` | `rgba(255,255,255,0.06)` | dividers, row separators |
| `border.default` | `rgba(255,255,255,0.10)` | inputs, cards |
| `border.strong` | `rgba(255,255,255,0.18)` | focus-adjacent, hover borders |
| `text.tertiary` | `#6B6B72` | timestamps, disabled (≥3:1 only for non-essential text) |
| `text.secondary` | `#A1A1AA` | column values, labels (~7:1 on `#0A0A0B`) |
| `text.primary` | `#EDEDEF` | names, numbers (~17:1) |
| `fill.inverse` | `#FAFAFA` | primary button, progress fill, focus ring |

- **Why near-black.** True black `#000` maximises OLED contrast, but it causes "black smear" on some OLED panels during scrolling, and it makes luminance elevation steps harder to see. Use `#0A0A0B`, and optionally offer a "True Black" toggle for OLED laptops. The smear claim is general knowledge and was not sourced here.
- **Elevation via luminance.** Each layer up adds about 3–4% L in OKLCH, plus a 1px top highlight (`inset 0 1px 0 rgba(255,255,255,0.05–0.08)`). Use shadows only for floating glass (sheet, menus, mini-widget). Smoke/scrim for modals: `rgba(0,0,0,0.5)` plus a 2–4px blur of the window behind.
- **Accent = white.** The primary "Add download" button is a white capsule with `#0A0A0B` text, the most salient element in the UI. Its hover lightens to `#FFFFFF` with a soft glow `0 0 0 4px rgba(255,255,255,0.08)`. Focus rings are 2px white at 2px offset (meets 3:1). Selection uses `surface.3` plus a 2px white left bar (or a white checkbox) rather than a blue fill.
- **Status without colour (download-specific):**
  - *Downloading:* white progress fill plus a moving sheen. The speed is shown in `text.primary`.
  - *Queued / waiting:* hollow (outline-only) progress track with a dotted or striped 1px pattern, and the label "Queued · #3" in `text.secondary`.
  - *Paused:* the fill freezes and drops to 40% white (`rgba(255,255,255,0.4)`), with a pause glyph and the label "Paused". There is no shimmer.
  - *Completed:* the progress bar collapses into a check glyph, the row text becomes `text.secondary`, and the size column shows the final size. The emphasis shifts to the file-type icon.
  - *Error:* the only permitted colour, a desaturated red (e.g. `#E5484D` at 85% or an even muted `#D4574F`), used only on the icon and the label. Alternatively stay pure monochrome with a filled-circle "!" glyph plus a diagonal-hatch track. Always pair with a text label (WCAG 1.4.1, use of colour).
  - *Seeding/uploading (torrents):* an inverted bar (white track, black fill) or an up-arrow glyph.
- **Reference aesthetics to study:**
  - Vercel/Geist for the token discipline and Geist Mono numerals.
  - Linear for neutral LCH elevation and density.
  - Raycast and Zed for keyboard-first density with no gratuitous animation.
  - Apple Pro apps (Logic, Final Cut) for dark neutral greys and white-only emphasis.
  - Teenage Engineering for confident typographic labels and grid discipline.
  - Arc for the playful-but-restrained glass panels.
  - Nothing OS: borrow its monochrome-plus-one-red discipline, but avoid the dot-matrix font for anything except possibly the big speed readout. Too much of it reads as gimmicky or "techy."

### Gaps
- I did not fetch Geist's actual dark-theme hex values (the page fetched lists roles only). The hex table above is a proposal.
- No primary source was fetched on OLED black smear or on Raycast, Zed, Teenage Engineering or Nothing design principles. Those references are based on general knowledge only.

## 4. Specific animation patterns for each part of a download manager

### Takeaway
Animate state changes that carry information: progress, speed, list membership, completion. Keep frequent and keyboard actions instant. Use springs for anything spatial and retargetable (progress, layout, sheets). Use rolling tabular digits for numbers that change every second. Throttle visual updates so a busy queue never looks noisy.

### Cited Findings
- NumberFlow animates number changes digit by digit:
  - Options: `transformTiming`, `spinTiming` and `opacityTiming`. Examples use 750ms with a `linear()` spring-like easing for transform/spin and 350ms ease-out for opacity.
  - It recommends `font-variant-numeric: tabular-nums` so digits don't shift.
  - `respectMotionPreference` defaults to true.
  - `trend` controls whether digits roll up or down.
  — [NumberFlow](https://number-flow.barvian.me/)
- Emil Kowalski:
  - Keep animations mostly under 300ms.
  - Consider how often an animation is seen, and never animate keyboard-initiated actions.
  - CSS transitions are interruptible and should be preferred.
  — [emilkowal.ski](https://emilkowal.ski/ui/great-animations)
- Rauno Freiberg: context menus and command menus should appear instantly. An element's origin should reflect its source, for example a window opening from the control that launched it. — [rauno.me](https://rauno.me/craft/interaction-design)
- Apple: menus "simply pop open to reveal the content," keeping the transition in place. Controls morph between contexts, and glass "materializes" in and out rather than fading. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Apple: highlight on touch-down, commit on touch-up, and allow cancel by dragging off. Grow transitions from the initial state toward the final state. — [WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)

### Inferences
Recommended per-component specs:

1. **Progress bar (table row and detail panel)**
   - *Shape:* row bars are 4px tall with fully rounded ends. The detail panel bar is 6–8px.
   - *Track:* `rgba(255,255,255,0.08)`. Fill: `#FAFAFA`.
   - *Smoothing:* the engine reports progress about every 250–500ms. Do not jump. Feed each new value as a spring target (`spring.progress`: 0.6s, bounce 0) so the fill glides and retargets with preserved velocity. Never let the fill go backwards except on a real reset, which should use a 200ms crossfade.
   - *Shimmer:* while actively receiving bytes, a 40%-width soft white gradient (`transparent → rgba(255,255,255,0.35) → transparent`) sweeps across the fill on a 1.6–2.0s linear loop, using `transform: translateX` only. Tie its speed loosely to throughput (slower when stalled; stopped when paused). Disable it entirely under reduced motion.
   - *Indeterminate (size unknown):* a 30% white segment travelling left to right with ease-in-out over 1.2s, loop.
   - *Percentage:* tabular numerals. Update it at most about 4× per second, with no digit roll (too busy at row scale), or a subtle 150ms crossfade.
   - *Segment view (Progress tab):* a grid of small rounded squares (one per piece or connection) that light from `surface.3` to white with a 120ms fade. This is a monochrome take on FDM's piece map, and it doubles as the "Connections" visual.

2. **Speed and size numbers (status bar, detail panel)**
   - Use a NumberFlow-style odometer: digits roll vertically with `trend` up or down.
   - Timing: spin about 450–600ms spring-like, opacity 200ms. This is shorter than NumberFlow's 750ms example because values update every second.
   - Use Geist Mono or Inter with tabular-nums. Units (MB/s) stay static and do not animate.
   - Smooth the displayed speed with an exponential moving average (e.g. α = 0.3 over 1s samples) so digits don't thrash.

3. **Live speed sparkline / graph**
   - A 1.5px white line with a gradient area fill (`rgba(255,255,255,0.12) → 0`), 60–120 samples.
   - Scroll new samples in from the right at a constant rate using a translateX of the path group, avoiding a re-layout. Interpolate the newest point with a 300ms ease-out.
   - Hover shows a crosshair and a tooltip with tabular numbers.
   - It belongs in the Progress tab, and optionally as a 24px-tall mini sparkline in the status bar.

4. **List insert, remove and reorder**
   - *Insert (new download):* the row expands from height 0 to its full height (`spring.smooth` 0.35s), while its content fades in (opacity 0→1, 200ms, 60ms delay) and translates Y from −4px to 0. If the source was the Add sheet, the sheet "drops" toward the new row's position (shared-element / FLIP), which is the spatial-consistency principle.
   - *Remove:* opacity → 0 over 150ms and scale to 0.98, then collapse the height with `spring.snappy`. Removal should be faster than insertion.
   - *Reorder (sort change, queue priority, auto-sort on completion):* FLIP layout animation with `spring.snappy` (0.3s, bounce 0). Stagger at most 15ms per row and cap the stagger at about 8 rows. Do **not** live-reorder rows by speed every second; reorder only on explicit sort or status change.
   - *Bulk operations* (select-all → delete 50 items): skip per-row animation above about 20 items. Do a single 150ms fade of the list body instead.

5. **Add-download sheet / modal**
   - Trigger: the "Add download" capsule or Ctrl+N. For keyboard invocation, consider a faster 0.25s variant.
   - Backdrop: a smoke scrim `rgba(0,0,0,0.45)` fading in over 200ms, plus a 0→6px blur on the window content.
   - Sheet: morph from the button. It scales from 0.96 → 1, translates Y from 8px → 0 and fades opacity 0 → 1 over 120ms, with `spring.sheet` (0.45s, bounce 0.12). Its transform-origin is the button's position (top-right).
   - Dismiss: 0.2s ease-in to scale 0.98 and opacity 0. Exits are faster than entrances.
   - Esc and click-outside dismiss it. A URL pasted while the sheet is open triggers a 150ms highlight pulse on the field.
   - Inside: the URL field auto-focuses. File-info rows (name, size, type icon) appear with a skeleton shimmer while the HEAD request resolves, then cross-fade to real values over 200ms.

6. **Bottom detail panel (General / Progress / Connections)**
   - *Expand/collapse:* animate the panel height with `spring.smooth` and keep the table scroll anchored.
   - *Splitter drag:* tracks the pointer 1:1. On release it snaps to a preset height with `spring.fling` if flung (project the velocity), otherwise it stays.
   - *Tab switch:* a sliding pill or underline indicator (shared "layoutId" element) moves with `spring.snappy`. Content crossfades over 150ms with no horizontal slide, so it stays mature and avoids motion sickness. Tab-switch motion should stay subtle; NN/g criticised "wiggling" tabs.
   - *Selection change in the table:* the panel content crossfades over 120ms. Do not re-animate the progress bars from 0. They should snap to the current value.

7. **Completion micro-interaction**
   - The row's progress bar fills to 100% and then contracts horizontally into a 14px circle (`spring.snappy`). A checkmark path draws in (stroke-dashoffset, 250ms ease-out).
   - A single soft white highlight sweep crosses the row once (400ms). There is no confetti and no colour.
   - The row text dims to secondary. The file icon gains an "Open" affordance on hover.
   - If the window is unfocused, show the mini-widget or toast (item 9) and a Windows native toast.

8. **Hover and press states**
   - *Rows:* hover background → `surface.2` over 80–120ms ease-out, with no movement. Row action icons (pause, open folder, more) fade in on hover, 120ms.
   - *Buttons:* press → `scale(0.97)` with a 100ms ease-out; release with `spring.micro`. The press highlight shows on pointer-down. Cancel on drag-off.
   - *Icon buttons:* hover shows a circular or rounded `rgba(255,255,255,0.06)` plate.
   - *Context menus:* appear instantly (or at most a 80ms opacity fade), with no scale.
   - *Checkboxes:* the check draws in over 150ms, and select-all ticks all rows simultaneously (no stagger).

9. **Dynamic-Island-style floating mini progress widget and toasts**
   - A frameless, always-on-top capsule (e.g. 280×44px, fully rounded) in a corner or top-center of the screen, with a glass recipe.
   - *Collapsed:* file icon, a tiny progress ring, and total speed as an odometer.
   - *Expand on hover:* it morphs into a 360×140 card listing the top 3 active downloads. Width, height and radius animate together with `spring.sheet` (0.45s, bounce 0.12); content fades in after 80ms.
   - *Drag:* draggable. On release it snaps to the nearest corner with momentum projection (`spring.fling`, bounce 0.15). This is the one place bounce is earned.
   - *Completion:* it briefly expands to show "Completed · filename" for 3s, then contracts.
   - *Toasts* (in-app, bottom-right): enter with translateY 16px → 0 and opacity, using `spring.smooth`. Stack them with a scale of 0.95 and 0.90 per depth (Sonner-style). Auto-dismiss after 4s. Hovering pauses the timer.

10. **Drag-and-drop a link onto the window**
   - On dragenter, a full-window overlay fades to a smoke scrim over 150ms, plus a 1.5px dashed or solid white rounded rectangle inset 12px. It scales from 1.01 → 1 with `spring.micro`.
   - A centered glyph and the label "Drop to download" appear.
   - On drop, the overlay contracts toward the Add sheet, which opens pre-filled.
   - On dragleave, the overlay fades out over 120ms.

11. **Tray popup**
   - Anchor it to the tray icon and grow it from the bottom-right (transform-origin bottom right) with `spring.sheet`. Use acrylic or glass.
   - Contents: global speed, a small sparkline, active items, a pause-all toggle and the speed-mode segmented control.
   - Dismiss instantly on blur. This is a frequently used surface, so keep it fast.

12. **Status bar**
   - *Speed-mode pill* ("LOW / MEDIUM / HIGH"): a segmented control with a sliding white thumb (`spring.snappy`). The thumb carries black text and the inactive segments use `text.secondary`.
   - *Global speed limiter toggle:* an iOS-style switch, with the thumb moving under `spring.micro` and the track filling white when on.
   - *Down/up speeds:* odometer digits.

13. **Skeleton and loading states**
   - Bars in `surface.2` with a 1.2s linear shimmer sweep at `rgba(255,255,255,0.04)`.
   - Show a skeleton only if loading exceeds about 150ms, to avoid flicker.

14. **Toolbar**
   - The search field expands from 200 → 320px on focus with `spring.snappy`.
   - The sort and filter dropdowns open instantly, using the menu rule.
   - Sort-direction chevron rotation: 180°, `spring.micro`.
   - The selection count ("3 selected") appears with a rolling-digit change, and bulk-action buttons slide in to replace the filter chips. This morph mirrors Apple's controls morphing between contexts.

### Gaps
- No published benchmarks were found for the ideal progress-bar smoothing constant or shimmer speed. The values above are design proposals for prototyping and tuning.
- NumberFlow's page shows example timings but does not state them as defaults.

## 5. Performance and accessibility (reduce motion, avoiding overload, 60/120Hz)

### Takeaway
Animate only transform and opacity on the compositor. Throttle data-driven redraws (progress, speeds) to 4–10Hz while the motion itself interpolates at display refresh rate. Honour the Windows "Animation effects" switch, which Chromium/Electron exposes as `prefers-reduced-motion`, by replacing spatial motion with short fades. Likewise honour "Transparency effects" by swapping glass for solid surfaces.

### Cited Findings
- Animate `transform` and `opacity` (compositing only). Padding and margin trigger layout and paint. Use CSS/WAAPI rather than rAF-driven JS when the main thread is busy; Vercel's dashboard dropped frames until its tab animation moved to CSS. — [emilkowal.ski](https://emilkowal.ski/ui/great-animations)
- Chromium on Windows derives `prefers_reduced_motion_ = !win_anim_enabled` from the system animation setting. — [Chromium animation_win.cc](https://chromium.googlesource.com/chromium/src.git/+/HEAD/ui/gfx/animation/animation_win.cc)
- The Windows 11 setting is Settings › Accessibility › Visual effects › Animation effects. On Windows 10 it is Ease of Access › Display › Show animations in Windows. — [MDN prefers-reduced-motion](https://developer.mozilla.org/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-motion) (via search summary)
- Apple: Reduced Motion "disables any elastic properties." Reduced Transparency makes glass frostier. — [Apple WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)
- Fluent 2: include a "no motion" option, constrain motion to the focused element, and avoid flashes and sudden motion. — [Fluent 2 Motion](https://fluent2.microsoft.design/motion)
- NN/g criticised iOS 26 for distracting, unnecessary animation. — [NN/g](https://www.nngroup.com/articles/liquid-glass/)
- WWDC18: "It's not just about framerate. It's what's in the frames." — [WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)

### Inferences
- **Reduced-motion mode (recommended):**
  - Springs become 150ms opacity crossfades.
  - Remove shimmer, sheen and rolling digits; digits swap instantly.
  - Progress fills still move, because the movement is information, but they move linearly in 200ms steps.
  - The mini-widget expands without the size morph.
  - The sparkline updates without scrolling interpolation.
  - Provide an in-app override ("Follow system / Full / Reduced / Off").
- **Transparency off or battery saver:** all glass becomes solid `surface.4` with a 1px border. Read the Windows "Transparency effects" setting (registry `EnableTransparency`, or the WinRT `UISettings.AdvancedEffectsEnabled`). These API names are from general knowledge and not verified here.
- **Throttle data:**
  - Coalesce engine events and push UI updates at 4Hz for rows.
  - Push 1Hz for speed odometers, after EMA smoothing.
  - Update only visible rows (virtualised table).
  - Pause all animations when the window is minimised or occluded.
  - Stop shimmer when more than about 20 rows are active; show it only on the selected and first visible N rows.
- **Refresh rate:** springs computed per frame (Motion, WAAPI `linear()`-encoded springs) are refresh-rate independent. Never key progress to frame counts. On 120/144Hz displays, avoid `backdrop-filter` on large animated regions. Blur only small floating surfaces, and never animate the blur radius on large areas (except the brief modal backdrop).
- **Budget:** at idle with N downloads active, the main thread should stay under about 5% CPU. Shimmer and odometers are the usual culprits, so profile them.

### Gaps
- The exact Electron/Tauri (WebView2) behaviour for `prefers-reduced-motion` and transparency mapping on Windows 10 vs 11 was not verified. The Chromium source line was seen via search snippet only.
- A Mozilla bug notes that the Windows switch also makes OS popups instantaneous, and that apps may diverge. App behaviour should be tested.

## 6. Critique of FDM's current UI and how to modernise it while keeping familiarity

### Takeaway
FDM's layout (toolbar → table → tabbed detail panel → status bar) is sound and familiar, and it should be kept. The dated feel comes from:
- generic flat chrome with weak hierarchy
- equal visual weight across all columns
- a thin, bare progress bar
- many always-visible controls
- static numbers
- abrupt state changes

Modernise through hierarchy, typography, material and motion rather than layout changes. NN/g's Liquid Glass critique is a warning against moving familiar controls around.

### Cited Findings
- FDM is mid-transition. Version 6.25 introduced a "new desktop UI style" as a beta, switchable in Preferences, and the classic UI still receives fixes in later builds. — [Neowin FDM 6.25.0.6016](https://www.neowin.net/software/free-download-manager-62506016/); [Neowin FDM 6.29](https://www.neowin.net/software/free-download-manager-62906379/)
- Older reviews: v5 was "revamped to a much cleaner look," but it lost v3.9's ability to show or hide each pane. — [TechSupportAlert](https://www.techsupportalert.com/node/8591)
- NN/g: changing established conventions (e.g. moving search) forces relearning. Controls that appear or disappear adaptively hurt predictability. — [NN/g](https://www.nngroup.com/articles/liquid-glass/)
- Rauno Freiberg: put frequent actions at Fitts's-law-friendly edges, and keep high-frequency surfaces unanimated. — [rauno.me](https://rauno.me/craft/interaction-design)

### Inferences (critique based on the described layout and general knowledge of FDM 6)
- **Keep (familiarity):**
  - toolbar order (select-all, sort, filter, Add, search, menu)
  - table columns
  - the bottom panel with General / Progress / Connections
  - the status bar with limiter, speeds and speed mode
  - keyboard shortcuts and right-click menus
- **Dated or cluttered, and the fix:**
  1. *Flat equal-weight columns.* Make Name the hero: 13px/500 primary text, a file-type glyph, and the domain as a secondary 11px line. Merge Status + % into one cell (bar + "62% · 1.2 GB of 2 GB"). Make Upload speed a column that auto-hides when no torrents are seeding. Right-align numeric columns with tabular numerals.
  2. *A thin, bare progress bar.* Use the rounded 4px spring-smoothed bar with a state-specific treatment (section 3).
  3. *Toolbar noise.* Collapse "Select all" into a header checkbox inside the table header row, as macOS Finder and Linear do. Turn Sort and Filter into quiet ghost dropdown pills. Make "Add download" the only filled (white) control. The search field becomes a rounded pill showing a ⌘K-style hint ("Ctrl+F").
  4. *Detail panel density.* Use a two-column grid with secondary labels and primary values; large file icon at the left; path shown as a truncated middle-ellipsis breadcrumb with a copy-on-hover button; the web page as a link with an external-link glyph; and priority as a segmented control. Allow the panel to collapse to a 0-height handle so the table can be the focus. This also restores the "show/hide pane" control that older FDM had.
  5. *Status bar.* Make it a slim 28px bar on `bg.sunken`. The speed mode becomes a segmented pill instead of a text menu, and the limiter becomes an iOS-style switch. Speeds use odometer digits with ↓/↑ glyphs.
  6. *Empty state.* Show a centered drop target ("Drop a link or press Ctrl+N") in monochrome line art, instead of an empty grid.
  7. *Window chrome.* Use a custom title bar merged with the toolbar (Windows 11 snap layouts preserved via the native caption buttons or WCO), an 8px window radius, and no visible separators between title bar and toolbar.
- **Avoid** the iOS 26 mistakes NN/g documented:
  - do not let controls move or hide adaptively
  - do not put translucent controls over the table
  - do not wiggle tabs
  - keep tap and click targets at least 28–32px on desktop

### Gaps
- No recent (2025–2026) professional review of FDM 6's UI specifically criticising clutter was found. The critique above is my design analysis, not a sourced consensus.
- Screenshots of FDM's new "desktop UI style" beta were not examined in this session.
