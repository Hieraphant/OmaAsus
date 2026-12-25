# H008 · Running windows

The release executable ran under KWin Wayland on a 1800 × 1080 virtual desktop. The Main client is 1100 × 700 and Quick is 460 × 510. These full desktop captures retain the compositor decorations and unused desktop. The guest ran as UID 1000 with a private session bus and synthetic readings. The captions describe actions in the emulator.

[Performance run](Dashboards.png) · [Execution and readback](Verification.md) · [Replay](Desktop-replay.md)

## Startup

Startup applied the two saved Balanced settings. Main shows the two independent opt-ins and Quick shows Low brightness. Both options were deliberately enabled in the disposable test file.

![Startup on the virtual desktop](Startup.png)

## Failure

Settings armed a one-shot failure. Selecting Performance in Quick failed the CPU fan request and blocked the dependent increase. The independent cap succeeded. PROCHOT has no readback.

![Failure on the virtual desktop](Failure.png)

## Before retry

Both Dashboards report the same result before recovery.

![Before-retry on the virtual desktop](Before-retry.png)

## Recovered

Quick retried the affected fan and boost. Both surfaces show three verified settings and one unverified command.

![Recovered on the virtual desktop](Recovered.png)

## Preview

Balanced is active again. Hybrid is still confirmed while the Main window previews Ultimate.

![Preview on the virtual desktop](Preview.png)

## Pending

Both surfaces report the pending MUX change. Hybrid stays selected until verification.

![Pending on the virtual desktop](Pending.png)

## Restart

Simulate restart completes in memory. The confirmed mode changes to Ultimate.

![Restart on the virtual desktop](Restart.png)

## ASUS

Main and Quick share one confirmed firmware pair. SAG is a separate read-only indicator.

![ASUS on the virtual desktop](ASUS.png)

## Processor

Both views read the same CPU policy with the Balanced profile active.

![Processor on the virtual desktop](Processor.png)

## Graphics

Main shows both devices. Quick uses its compact device selector.

![Graphics on the virtual desktop](Graphics.png)

## Cooling

The CPU fan and its active table remain distinct from the saved settings in the current app profile.

![Cooling on the virtual desktop](Cooling.png)

## Settings

Common profile selection with full management in Main and the compact Quick controls.

![Settings on the virtual desktop](Settings.png)

## Dashboard

Both Dashboards after returning from the device pages.

![Dashboard on the virtual desktop](Dashboard.png)
