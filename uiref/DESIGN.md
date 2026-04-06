# Design System Specification

## 1. Overview & Creative North Star: "The Digital Atelier"
This design system is anchored by the concept of **The Digital Atelier**. Unlike generic productivity tools that feel like rigid databases, this system treats the digital workspace as a physical, high-end writing desk. It prioritizes the "flow state" of a writer by blending the structural reliability of macOS with the breathability of premium editorial design.

We break the "template" look through **Intentional Asymmetry** and **Tonal Depth**. By moving away from traditional lines and boxes, we use negative space and subtle shifts in surface luminance to guide the eye. The interface does not "contain" the user; it recedes to let the text breathe.

---

## 2. Colors & Surface Logic
The palette is built on a foundation of sophisticated neutrals, punctuated by a signature "Comedy Purple" (`#8B5CF6`)—a color that feels both creative and authoritative.

### The "No-Line" Rule
To achieve a premium, Mac-native aesthetic, **explicitly prohibit the use of 1px solid borders for sectioning.** Boundaries between the sidebar, editor, and inspector must be defined solely through background color shifts.
- **Sidebar:** `surface-container-low` (#f1f4f7)
- **Main Editor:** `surface` (#f8f9fb)
- **Inspector/Panels:** `surface-container` (#eaeef2)

### Surface Hierarchy & Nesting
Treat the UI as a series of physical layers. We use the Material surface tiers to create depth:
- **Level 0 (Base):** `surface` (#f8f9fb) for the primary writing canvas.
- **Level 1 (In-set):** `surface-container-lowest` (#ffffff) for card-based score summaries or floating elements.
- **Level 2 (High-Focus):** `surface-container-high` (#e2e9ee) for active states or temporary pop-overs.

### The "Glass & Gradient" Rule
For the Mac-native toolbar and floating comment bubbles, use **Glassmorphism**. Apply `surface` with 80% opacity and a `20px` backdrop-blur. 
- **Signature CTA:** For primary actions (e.g., "Publish" or "Review"), apply a subtle linear gradient from `primary` (#6d3bd7) to `primary_dim` (#612aca) at a 135-degree angle. This adds a "jewel" quality that flat colors lack.

---

## 3. Typography
The typography strategy is "Native Editorial." We use San Francisco (system) for the utility of the UI and Inter/Manrope for the creative output.

- **The Display Scale (Manrope):** Use `display-lg` and `headline-md` for document titles and major headings. Manrope’s geometric clarity provides a modern, "Notion-adjacent" feel while remaining distinct.
- **The Body Scale (Inter):** Use `body-lg` for the editor. Inter is the workhorse here, chosen for its high x-height and readability. For the "Editor" experience, set the line-height to 1.6 to ensure a relaxed reading pace.
- **Utility (System SF):** All labels (`label-md`, `label-sm`) and breadcrumbs must use the native system font to anchor the app within the macOS ecosystem.

---

## 4. Elevation & Depth
In this system, depth is a function of light, not lines.

- **The Layering Principle:** Avoid shadows on static elements. Instead, place a `surface-container-lowest` card onto a `surface-container-low` background. This creates a "soft lift."
- **Ambient Shadows:** For floating elements like comment bubbles or context menus, use an extra-diffused shadow: `box-shadow: 0 12px 40px rgba(43, 52, 56, 0.08)`. The shadow color is a low-opacity version of `on-surface` to mimic natural light.
- **The "Ghost Border" Fallback:** If a border is required for accessibility, use `outline-variant` at 15% opacity. Never use a 100% opaque border.
- **Vibrancy:** The Mac toolbar must utilize the `surface_container_low` token with a backdrop blur to allow desktop wallpapers to subtly bleed through, grounding the app in the OS.

---

## 5. Components

### Sidebar & Navigation
- **Sidebar Items:** Use `md` (0.375rem) corner radius for hover states. Use `surface-container-high` for the hover background and `primary` (#6d3bd7) for the active indicator—a subtle 2px vertical "pill" on the far left.
- **Breadcrumbs:** Use `label-md` in `on_surface_variant`. Use a simple `/` divider with 16px horizontal padding.

### Buttons
- **Primary:** Gradient fill (`primary` to `primary_dim`). White text (`on_primary`). `lg` (0.5rem) roundedness.
- **Secondary:** Ghost style. No fill, `on_surface` text. On hover, apply `surface-container-high`.
- **Tertiary (Tool buttons):** No background. Use `on_surface_variant`. Size: 32x32px with `md` radius.

### Cards (Score Summaries)
- **Style:** Forbid dividers. Use `surface-container-lowest` backgrounds. 
- **Padding:** 24px (1.5rem) internal padding. 
- **Header:** Use `title-sm` in `primary` to denote the metric being measured.

### Floating Comment Bubbles
- **Visuals:** Use the Glassmorphism rule (80% opacity `surface` + blur). 
- **Border:** Use a "Ghost Border" of 10% `primary`.
- **Placement:** Offset 12px from the text highlight to maintain "breathability."

### Input Fields
- **Minimalist State:** No border. A subtle `surface-container-highest` bottom-only stroke (2px).
- **Active State:** The bottom stroke transforms into `primary`. Helper text uses `label-sm` in `on_surface_variant`.

---

## 6. Do's and Don'ts

### Do
- **Do** use negative space as a separator. If you think you need a line, try adding 16px of padding instead.
- **Do** lean into the "Comedy Purple" for moments of delight, such as successful "Review" highlights or progress bars.
- **Do** ensure all floating panels use backdrop-blur to maintain the macOS "Vibrancy" feel.

### Don't
- **Don't** use pure black (#000000) for text. Use `on_surface` (#2b3438) to keep the contrast high but the feel "organic."
- **Don't** use standard macOS default buttons. Every component should feel like it was custom-milled for this specific writing experience.
- **Don't** overcrowd the toolbar. If a feature isn't essential to the current writing mode, hide it in a "More" menu or the sidebar.