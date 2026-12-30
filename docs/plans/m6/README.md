# M6: simpler interface

The owner finds the application hard to read. On a phone, the overview starts with 13 figures of the same size; the chart is on the third screen and the holdings on the fourth. Nine sections, five of them behind "More". One asset is spread over the overview, a dialog, *Assets* and *Transactions*.

| Increment | Brief | Tier | Depends on |
|---|---|---|---|
| M6.1 Home and holdings | [m6.1](m6.1-home.md) | Normal | – |
| M6.2 Navigation, adding, operations | [m6.2](m6.2-navigation.md) | Normal | – |
| M6.3 One page for each asset | [m6.3](m6.3-asset-page.md) | Normal | M6.1, M6.2 |

## Rules of M6
- **No figure, function or warning disappears.** Trading 212 had to undo a redesign because figures were gone and basic ones needed more taps. Each increment lists where everything went.
- **A figure switches when it is touched.** No separate button for it. It is a real `<button>` around the amount, with an accessible name that says what it shows and what it switches to, 44 px, reachable with the keyboard, and its state is remembered.
- Data format, results, requests to the sources, synchronisation and backups do not change.
- Calm look: the existing colours, few borders, one large figure per screen, short plain words. No new dependency, no new font.
- An existing test may follow a control that moved or was renamed; it must keep checking the same behaviour. List every changed assertion in the report.
