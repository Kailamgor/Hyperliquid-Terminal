# NOTICE — open-source references and licences

Hyperliquid Terminal (formerly HLWall) is MIT-licensed (see Cargo.toml). Parts of the UI design and
interaction logic were informed by the open-source projects below.
Licences were checked before use. MIT / Apache-2.0 material may be
adapted with attribution (this file); GPL material was **not** copied —
only architecture concepts were studied and re-implemented from scratch.

| Project | Licence | What was used / learned | Copied code? |
|---|---|---|---|
| egui / eframe (emilk/egui) | MIT OR Apache-2.0 | The GUI framework itself; `SidePanel` app-level navigation pattern, `selectable_label` / `Button::selected` segmented controls, `Mesh` batching API | Framework dependency only; no source copied into this repo |
| StarSparkleNova/manatee-file-manager | MIT | Card-style sidebar concept: rounded nav rows, hover tint, collapsible sidebar with remembered state, ocean-teal accent | No verbatim code; sidebar rows re-implemented in `src/main.rs` (`nav_item`) following the same visual pattern |
| userFRM/egui-charts | Apache-2.0 | Evaluated as chart renderer — **not adopted**: current line needs egui 0.37 (stable 0.2.0 needs egui 0.33.3), this app is on egui 0.32; upgrading the whole GUI stack for it was judged too risky. Its interaction model (crosshair snap, clamped pan, zoom controls) was re-implemented in `src/chart.rs` | No |
| SacredWizard/luxel | Apache-2.0 (as reported) | Evaluated — newer/less mature; not adopted, same reasoning as above | No |
| sinklon/depth | GPL-3.0 | Dense trading-terminal sidebar layout concept only | **No — GPL, nothing copied**; layout re-implemented from scratch |
| fathah/hermes-desktop (Hermes One) | MIT | Settings page layout (2.9.39): centred narrow column (their settings modal caps at 1000px, container padding 24/32px), section cards (padding 20px, 12px uppercase muted section titles), settings rows as left label/hint + right-aligned control with hairline row dividers. Layout values adapted and re-implemented in egui (`src/settings_ui.rs`); no React/CSS code copied. Copyright (c) 2026 github.com/fathah |
| egui_animate / egui_animation | MIT OR Apache-2.0 | Animation architecture reference (2.9.48): normalized 0..1 progress driving scoped painter, easing helpers. Evaluated as dependency — egui_animate 0.2 matches egui 0.32 but only transitions Ui state (no hold/particle/glow primitives), so patterns were re-implemented in `src/anim.rs`; no code copied |
| halilozel1903/ConfettiKit | MIT | Particle pattern reference (2.9.48): rectangle-perimeter emitter, seeded deterministic particles, closed-form gravity/drag/fade. SwiftUI library, not usable as Rust dependency; border-firework re-implemented in `src/anim.rs`; no code copied |
| Jakubantalik/Libraries.dev (Border beam, Thinking orbs) | MIT | Effect pattern reference (2.10.15): travelling border glow with bloom layers + pulse-inner breathing frame; dotted-orb state indicator (searching scan meridian; on the Grid Ripple event card since 2.10.62, five states). React/npm components cannot run in Rust egui, so patterns re-implemented in `src/anim.rs` (`border_beam_color`, `thinking_orb`); no code copied, no dependency added. Copyright (c) Jakub Antalik |
| motiondivision/motion (Motion, formerly Framer Motion) | MIT | Spring pattern reference (2.10.50): stiffness/damping interaction feedback re-implemented as closed-form `anim::spring_pop` (stiffness 320, damping 26) for indicator/card arrival; npm package cannot run in Rust egui, no dependency added, no code copied. Copyright (c) Motion contributors |
| Cryexc (Jose Donato, cryexc.josedonato.com) | Proprietary -- Terms of Use: author keeps all rights, personal non-transferable revocable licence to use the app, copying prohibited; no public source repo for the terminal found (only separate cryexc-history / cryexc-backend protocol repos; terminal itself is closed C++/Dear ImGui/WASM) | Checked 2026-12-26 for 2.10.28 at user request. **Nothing taken**: no code, no assets, no icons, no text. Only generic orderflow concepts/language already in this app (footprint / DOM ladder / live heatmap / multi-exchange aggregation) were independently implemented in Rust egui in 2.10.27-2.10.28; 2.10.29 adds only generic visual language (deep-black panel ground, monospace numerals, purple large-cluster blocks, capped-alpha heatmap band) written from scratch -- still no code, assets, icons or text taken | **No -- no licence to copy** |
| Master UI (Aron, @aron1tw, ui.master.co) | Commercial UI course/reference; no licence to copy code | UI detail concepts only (2.10.64, user-approved): six-layer soft shadow, menu edge auto-flip, toggle off-state highlight, slider fill-to-thumb, hold press/release feel, enlarged hit areas for small buttons. exe is Rust egui with no CSS; every effect re-implemented from scratch in `src/anim.rs` / `src/settings_ui.rs`; no CSS, code, assets or text taken | No |
| LuxAlgo Vela | Apache-2.0 (TypeScript/WebGL) | Evaluated earlier; not used — web library, would need a WebView frontend, contradicting the pure-Rust design | No |

All chart geometry (mesh-batched candles/lines/volume), SQLite storage,
API client, sidebar, settings and i18n code in this repository was written
for Hyperliquid Terminal. Where a pattern matches a reference project, it is a common
egui idiom (panels, selectable buttons, collapsing headers) rather than
copied source.
