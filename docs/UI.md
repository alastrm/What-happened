# Event explorer

The owner supplied Better Stack’s log explorer as the density and layout reference. What Happened? keeps its Windows frame, native tray and local investigation workflow. The waveform mark, category rail, severity scale and time marker belong to this app. No remote assets, chart library, motion loop or extra frontend runtime.

## Reading history

- Start with the local calendar day. Select a category in the left rail or a severity in the toolbar to apply it immediately. Press Enter in search or click the return arrow. Use the date button for local start and exclusive end. The crossed filter restores today and clears search, category and severity.
- The histogram counts matching records across all pages. Each of 96 equal elapsed-time intervals stacks source severities. Hover for the local interval, total and breakdown. The selected record marks its interval. Empty intervals can include future time or missing coverage. They do not establish that nothing occurred.
- The bottom strip retains the original totals for the entire date range, independent of other filters. Page arrows use the existing time and ID cursor. New commits offer refresh without moving the current selection. Initial empty history can refresh automatically.
- Rows use 36 px spacing, local date separators and millisecond timestamps. Click or keyboard-activate a row to read precise UTC values, provenance and available device fields. Drag the left edge of the inspector or focus it and use Left/Right in 16 px steps. Close with Escape or the close button. Nearby events resets filters to the surrounding minutes across all sources.
- At narrow desktop sizes navigation becomes a labeled icon rail. The inspector overlays the table where needed. Narrow tables keep time, severity and event text, with category in the inspector. The minimum native window is 720 × 520.
- Source coverage shows each source, last success, errors and up to 50 gaps intersecting the selected period. The status indicator opens the same view. The adjacent pause/resume button controls recording. Settings includes language and desktop Quit. Closing the window still releases the UI and keeps the recorder in the tray.

## Language and evidence

On first desktop start Rust reads the current Windows UI language, selects Russian for Russian and English otherwise, and saves the preference in the local application data directory alongside history. Settings changes apply to the window and tray without restarting collection. This survives destruction of the InPrivate WebView. Fixture preferences use browser storage only.

The UI translates generated descriptions, severity and category names, health and gap reasons. Technical IDs, providers, channel keys, device strings and precise UTC evidence remain unchanged. M1 does not collect publisher message bodies. Search still matches the original stored title, numeric event ID and native identifier. A translated phrase need not match the original English title. The native date input and its popup can follow the runtime locale.

## Screenshots

These are labeled browser fixtures, with no private Windows history. Run npm run fixture to reproduce them.

[English](screenshots/en.png) · [Русский](screenshots/ru.png)
