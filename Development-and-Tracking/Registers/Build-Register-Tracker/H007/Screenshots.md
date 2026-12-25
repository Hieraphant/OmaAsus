# H007 · Running windows

These are unmodified screenshots from the simulated release in the private Wayland guest. Main is 1100 × 700 and Quick is 460 × 510. The full desktop is included to show window stacking. The final two columns use separate Iced renders of the same application to show content below the fold. They can include unused canvas. Telemetry values vary between samples.

| Page | Main | Quick | Iced Main | Iced Quick |
| --- | --- | --- | --- | --- |
| Dashboard | [Window](Dashboard.png) | [Window](Quick-Dashboard.png) | [Page](Dashboard-full.png) | [Page](Quick-Dashboard-full.png) |
| Processor | [Window](Processor.png) | [Window](Quick-Processor.png) | [Page](Processor-full.png) | [Page](Quick-Processor-full.png) |
| Graphics | [Window](Graphics.png) | [Window](Quick-Graphics.png) | [Page](Graphics-full.png) | [Page](Quick-Graphics-full.png) |
| Cooling | [Window](Cooling.png) | [Window](Quick-Cooling.png) | [Page](Cooling-full.png) | [Page](Quick-Cooling-full.png) |
| ASUS | [Window](ASUS.png) | [Window](Quick-ASUS.png) | [Page](ASUS-full.png) | [Page](Quick-ASUS-full.png) |
| Settings | [Window](Settings.png) | [Window](Quick-Settings.png) | [Page](Settings-full.png) | [Page](Quick-Settings-full.png) |

## Window behavior

- [Processor after raising Main above Quick](Main-covered.png), [Graphics after tab change](Graphics.png) and [Main after minimizing, closing Quick and restoring from the tray](Main-restored.png).
- [Quick restored without a tray](Quick-restored.png). The prior toggle produced an empty desktop.
- [Overdue graphics detail](Graphics-stale.png) shows stale extended data beside a fresh runtime sample. Compare the later [populated tables](Graphics.png).

## Interaction and error cases

- [First saved floor versus proposed ceiling](Frequency-conflict.png) and [governor versus EPP](EPP-conflict.png).
- [Quick RX controls](Quick-RX.png), [missing power label](Unverified-PPT.png) and [linked fan points after dragging](Quick-Drag.png).
- [Brightness-only save with no live RGB state](Brightness-only.png) and [a preference error inside Quick Sources](Preference-error.png).

![Main Processor in the Wayland guest](Processor.png)

![Quick Settings above the main window](Quick-Settings.png)
