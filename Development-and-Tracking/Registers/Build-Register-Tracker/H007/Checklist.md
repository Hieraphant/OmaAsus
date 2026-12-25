# H007 · 100-item checklist review

The [interactive checklist](../../../../Verified-Hardware-and-Checklist/Checklist/FA617NT-Checklist-v3.html) was compared with the release application, real Iced event tests, fixture results and source. The original item IDs below identify the precise requirements. The reference HTML and its review flags were left unchanged.

**Covered** means the requested behavior was accounted for in the read-only build, including approved decisions. **Partial** means the visible controls or local behavior were reviewed but the requirement also depends on execution or verification outside this objective. The counts are a coverage review, not a count of automated tests or physical validations.

| Covered | Partial | Total |
| --- | --- | --- |
| 73 | 27 | 100 |

[H006 dispositions](Findings.md) · [Evidence and limitations](Verification.md) · [Window captures](Screenshots.md)

## Dashboard · 8

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 1 | Active app profile · `win01-6bc18003` | Partial | Local profile selection and helper status are separate. Retry remains inactive. There is no hardware result to aggregate. | S2 |
| 2 | Temperature history · `win01-ba4a2340` | Covered | Tctl and the two PCI-specific edge traces share one chart. Hover shows a historical point. Plotting splits at missing samples. | — |
| 3 | CPU and GPU activity · `win01-8b187d4e` | Covered | CPU load and clock and RX load and clock stay paired. Suspended RX shows Sleeping without replacing it with the 680M. | — |
| 4 | CPU, APU and dGPU readings · `win01-a1ddca7a` | Covered | Three thermal and power pairs, sustained limit and APU age are present. Hotspot and skin measurements stay distinct. | — |
| 5 | CPU and GPU fans · `win01-9389ed21` | Covered | Separate fan bars and peaks in Main. One missing CPU fan and one valid stopped GPU fan remained distinguishable. | X1 |
| 6 | Other temperatures · `win01-6333a162` | Covered | Other temperatures follow the available drive, DIMM and board sensors. No duplicate CPU or GPU row. | — |
| 7 | Power sources · `win01-847ad5f2` | Covered | One PPT fast plot. APU package, APU PPT and RX draw remain separate. RX power is withheld without a confirmed PPT channel. | G1 |
| 8 | Sample history · `win01-7a2504a9` | Covered | History count matched the native sample count in every scenario. Redraws and a second consumer did not add samples. | — |

## Processor · 34

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 9 | Governor · `win02-fb71215e` | Covered | Both governors appear. Current governor and draft can differ. | — |
| 10 | Energy performance preference · `win02-cefb9b78` | Covered | Six choices including Custom. Saved and pending EPP are checked against the resulting governor. Powersave permits EPP. | P3 |
| 11 | Core boost · `cpu-boost` | Covered | Core boost has its own toggle and key. Execution remains deferred. | — |
| 12 | SMT (threads) · `win02-5665cf30` | Covered | SMT is independently editable. No SMT write was attempted. | — |
| 13 | Frequency ceiling · `win02-a94e4575` | Covered | Typed MHz and continuous first dragging use current positive driver bounds. Missing or invalid counterpart values prevent an unsafe local save. | P2, P4, P5 |
| 14 | Frequency floor · `win02-cdd7eea4` | Covered | Live and saved limits must both be consistent with the draft. A 4,200 MHz floor and 3,000 MHz ceiling were rejected across separate saves. | P2, P4, P5 |
| 15 | Processor identity · `win02-e01e300e` | Covered | CPU model, physical cores, threads, driver and pstate status appear in both views. | — |
| 16 | Tctl, Fastest core and Load · `win02-3ba85d1e` | Covered | Tctl, fastest clock and load occupy distinct fields. Missing load did not remove a valid MHz reading. | — |
| 17 | Package temperature · `win02-4e2da522` | Covered | The k10temp plot has a dynamic temperature scale and gaps. Quick can expand the plot and core list. | Q2 |
| 18 | Cores · `win02-db20aff3` | Covered | Clock tiles, proportional load bars and preferred markers appear in Main and in Quick’s expandable details. | Q2 |
| 19 | Apply and Revert · `win02-39ed15ad` | Partial | Revert is local to native edits. Execution of only changed keys is pending. | — |
| 20 | Save into active profile · `win02-30a5d41c` | Partial | Merged CPU requests keep prior settings and reject conflicts. The approved TSV format remains. Remembering a successful hardware Apply awaits the writer. | P2, P3, S4 |
| 21 | Power and thermal limits · `win03-22d4d0ce` | Covered | All 15 numeric inputs and both behavior requests remain on Processor. The grid preserves input focus as the column count changes. | P1 |
| 22 | APU telemetry · `win03-a1ddca7a` | Covered | Five APU values plus sample age. Fast power and STAPM limit use distinct shared keys. | — |
| 23 | Request and readback · `win03-4faffd19` | Covered | Blank requests are unmanaged. LIMIT, VALUE and non-readable fields are separately labeled. | — |
| 24 | Sustained power (STAPM) · `win03-52ab7769` | Covered | STAPM limit and value use watts. The request parser supports mW precision. | — |
| 25 | Fast power limit · `win03-68d55003` | Covered | PPT fast limit and live value share the Dashboard power channel. | — |
| 26 | Slow power limit · `win03-f881443e` | Covered | PPT slow limit and value display together. Live text input remained associated with PPT slow during resize. | P1 |
| 27 | APU slow power limit · `win03-304ec3e2` | Covered | APU slow kept its independent input during the Quick resize test. | P1 |
| 28 | Skin control power limit · `win03-79c24ab9` | Covered | STT_MIN_LIMIT is shown in W when a readable PMF value exists. Owner verification stands. No mailbox operation was attempted. | — |
| 29 | STAPM time constant · `win03-c08436d5` | Covered | StapmTimeConst shows the observed seconds and STT note. The test value was 1 s. | — |
| 30 | Slow time constant · `win03-e28d2864` | Covered | SlowPPTTimeConst is separate from STAPM time. The test value was 5 s. | — |
| 31 | Core temperature limit · `win03-c08eadd5` | Covered | THM LIMIT CORE and THM VALUE CORE appear together, separate from native Tctl. | — |
| 32 | APU skin temperature target · `win03-821257b6` | Covered | APU skin limit and measurement are displayed in °C. | — |
| 33 | dGPU skin temperature target · `win03-ddcdab67` | Covered | dGPU skin limit and measurement are distinct from RX edge and hotspot. | — |
| 34 | CPU sustained current (TDC) · `win03-eb71a478` | Covered | TDC VDD limit and live current pair are shown in A. | — |
| 35 | SoC sustained current (TDC) · `win03-a0469362` | Covered | TDC SoC limit and live current pair are shown in A. | — |
| 36 | CPU peak current (EDC) · `win03-0a2b0bd0` | Covered | EDC VDD limit and live current pair are shown in A. | — |
| 37 | SoC peak current (EDC) · `win03-b6aaa07b` | Covered | EDC SoC limit and live current pair are shown in A. | — |
| 38 | PROCHOT recovery ramp · `win03-06d823b2` | Covered | Raw recovery input is labeled as having no readback. There is no fabricated current value. | — |
| 39 | RyzenAdj performance mode · `win03-e11691a3` | Covered | Two optional choices share a single draft key. Selecting the same choice clears it. Neither claims live state. | — |
| 40 | Apply requested values · `win03-d80d1012` | Partial | Apply requested values is inactive. Command ordering, comparison, failure retention and Retry await execution. | — |
| 41 | Save, load and clear · `win03-8ffaf768` | Covered | Save, Load profile draft and Clear draft are local to the RyzenAdj group. Individual saved overrides can also be cleared here. | X2 |
| 42 | Automatic readings · `win03-b2eea139` | Covered | The shared APU snapshot supplies eleven pairs and three supplemental settings. No manual refresh or extra window is required. | — |

## Graphics · 10

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 43 | Device and activity · `win04-c04928cd` | Covered | 680M identity, activity, VRAM, PPT, measured clock and rail voltages are present. Runtime and detail samples have distinct ages. | G3 |
| 44 | Performance mode · `win04-1237ed8d` | Covered | Eight choices are separate from the current level. The shared fabric and SoC warning is present. | — |
| 45 | Apply, Discard draft, Save active profile, Refresh · `win04-8a178661` | Partial | Refresh, discard and per-PCI local save are present. Actual 680M application is inactive. | — |
| 46 | PCIe, memory and clock tables · `win04-f95cbeb9` | Covered | PCIe, activity, memory, six DPM tables and the clock/voltage table appear. Measured clocks are separate from marked states. | — |
| 47 | Device and activity · `win04-d3fa6599` | Covered | RX load, VRAM, measured clock, hotspot, voltage and thresholds use PCI-specific readings. Failures retain reason and age. Suspended state is separate. | X1, G3 |
| 48 | Performance mode · `win04-f2c076a0` | Covered | All eight choices are independent of cap validity. A valid mode may be saved alone under the approved policy. | G2 |
| 49 | RX power, current cap and limits · `win04-1230508b` | Covered | Average, current, default and both end points are directly sampled while available. The channel must be PPT before the cap editor is enabled. | G1 |
| 50 | Power cap request · `win04-fe7df5bb` | Partial | Validated fractional, unavailable and changing limits. Local cap-only saves preserve modes. Saved values outside the range are skipped. Final revalidation at hardware execution is deferred. | G1, G2 |
| 51 | Apply, Discard draft, Save active profile, Refresh · `win04-a1679c9a` | Partial | The RX draft survives refresh. Discard reloads saved settings. Live Apply is inactive. | — |
| 52 | PCIe, memory and clock tables · `win04-19e89c0a` | Covered | Six DPM tables, PCIe, memory vendor, both SmartShift fields, default cap and power channel are present. Extended detail age uses the table snapshot. | G1, G3 |

## Cooling · 5

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 53 | CPU fan and GPU fan · `win05-e76d5016` | Covered | Fan selection changes the curve in place. Firmware table and profile settings are shown separately from OS mode. | — |
| 54 | Live readings · `win05-969ba21a` | Covered | Independent RPM and peak labels in both views. A first missing input, one missed refresh, provider loss and a genuine stop are distinguished. | X1 |
| 55 | Auto (2) and Custom (1) · `win05-c8c7f6ea` | Covered | Auto and Custom share one saved-curve parser. Corrupt values cannot select either or propose a PWM command. | C1 |
| 56 | Eight-point curve and group dragging · `win05-c75963d0` | Covered | A rightward and upward group drag ended at 93–100 °C in 1 °C steps, all at 100%. One save occurred on release. A 0% point rendered. | — |
| 57 | Presets and saving · `win05-ecd88324` | Partial | Three preset arrays and local saves with Undo are present. Hardware curve updates and their results are deferred. | C1 |

## ASUS · 10

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 58 | GPU Mode · `win09-76f42be2` | Covered | One selector uses Integrated (1,1), Hybrid (0,1) and Ultimate (0,0) in disable/MUX order. Invalid pairs show Unknown. No ownership gate. | — |
| 59 | Smart Access Graphics · `win09-a32fbd6d` | Covered | SAG is an independent read-only BIOS result. Missing or invalid input does not decide the GPU mode. | — |
| 60 | Panel Overdrive · `win09-9f6bbf1d` | Partial | Current Panel Overdrive state is displayed. The two hardware actions remain inactive. | — |
| 61 | Firmware transition order · `win09-f4cc786f` | Partial | The plan uses Hybrid as the intermediate step and avoids (1,0). Executing and verifying each intermediate state is deferred. | — |
| 62 | Restart notification · `win09-9a774a05` | Partial | The confirmation preview describes restarts. Durable continuation and fresh post-restart checks are pending. | — |
| 63 | Apply change and Cancel · `win09-f50affe0` | Partial | The target and Cancel are shared. Hardware Apply, interrupted workload checks and revalidation are pending. | — |
| 64 | Brightness · `win06-71f17897` | Partial | Off through High respect the reported maximum. Unknown or stale maximum blocks brightness edits. Direct brightness actions remain inactive. | A2 |
| 65 | Effect · `win06-412b1daf` | Partial | Off, Breathing and Strobing use the documented temporary six-field preview. The hardware click path is inactive. | — |
| 66 | Speed · `win06-7ebd764c` | Partial | Slow, Medium and Fast are present. Unknown RGB state is represented. Actual command execution is deferred. | — |
| 67 | Save to profile · `win06-a311cea3` | Covered | A brightness-only save retained effect and speed despite missing RGB readback. An explicitly cleared effect stayed cleared. Only successfully saved keyboard edits were consumed. | A1 |

## Settings · 18

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 68 | Hardware helper and manual setup · `win10-bc453f80` | Covered | Manual setup and Re-check are available. The offline session shows the helper state. No service activation was attempted. | — |
| 69 | Reapply on resume or charger change · `win10-185ee640` | Partial | Resume and charger reapply is visible, off and inactive. No background hardware actions ran. | — |
| 70 | Quick mini window · `win10-b760c4f6` | Covered | Width, height cap, margin, opacity and anchor controls are present. Quick scrolls below fixed tabs. KWin retains authority over placement. | Q2 |
| 71 | System tray and Quit · `win10-9d8ca56c` | Covered | The test watcher exercised both windows, middle-click, profiles, reopening, both closing orders and Quit. A separate trayless run minimized and restored Quick. | Q3, Q4 |
| 72 | Detected hardware · `win10-6db3eaa3` | Covered | The folded inventory includes the platform, CPU, two GPUs, fans, keyboard, battery, kernel, paths and power-profiles-daemon. | — |
| 73 | Apply once at startup · `win10-c26b435b` | Partial | Apply once at startup is visibly off and inactive. Startup or tray reopen hardware behavior cannot be certified. | — |
| 74 | Shared sensor sampling · `win10-847ad5f2` | Covered | One shared 1–5 Hz control. At 2 Hz the native interval is 500 ms. APU reports and extended tables have separate schedules. | — |
| 75 | Independent OS power mode · `win10-7a2504a9` | Partial | OS mode controls are separate from local profiles. No selected OS mode is stored or monitored. The actions are inactive. | — |
| 76 | App profiles in Settings · `win07-bc35177e` | Covered | Profile management is part of Settings in Main and Quick. The tray menu reflected a newly created profile. | — |
| 77 | New and saved profiles · `win07-80412329` | Covered | New selects an empty profile for inspection. Conflicting generated names get unique suffixes and persist on reopen. | S1 |
| 78 | Name and status · `win07-082d297c` | Covered | Active and default status are distinct. Rename and generation use the same name check as file validation. | S1 |
| 79 | Saved settings · `win07-46030a33` | Covered | Settings lists saved CPU, power, per-GPU, per-fan and keyboard overrides individually. Pending edits are separate. | X2 |
| 80 | Activate, duplicate, make default and delete · `win07-86bc465d` | Partial | Duplicate, default, local selection and protected deletion were checked. Hardware activation remains inactive. | S1 |
| 81 | Save from each device page · `win07-847ad5f2` | Covered | Local saves on each page target the active profile. Clear and Undo act on saved overrides. Unrelated values and unsaved drafts were preserved. | P2, P3, A1, X2, S4 |
| 82 | Apply saved values only · `win07-7a2504a9` | Partial | Only saved overrides are represented in the profile. Activation, filtering of actual commands and verification are pending. | — |
| 83 | Record a keyboard shortcut · `quick-shortcut` | Covered | The originating window owns key capture. Other-window navigation cannot cancel it. Acceptance, cancellation, repeat filtering and clearing are local. Desktop global registration is external. | Q4, S3 |
| 84 | Clear a setting · `saved-clear-one` | Covered | A saved RX cap was cleared in Main and recovered through Undo in Quick. The dedicated Settings operation is shared. | X2 |
| 85 | Clear profile settings · `saved-clear-profile` | Covered | Clear all and Undo worked across windows on a duplicate. The profile and unsaved drafts remained separate. | X2 |

## Quick · 8

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 86 | Window controls · `win11-88dbe843` | Covered | Fixed identity, helper, expand and close controls. Expanding with ASUS selected transferred that page to Main. Normal tray activation and trayless restore were checked separately. | Q3, Q4, Q1 |
| 87 | Switch tabs in place · `win11-01231fb7` | Covered | Six tabs remain in place in two rows in the default Quick view. Navigation preserves shared drafts and leaves Main on its own page. | — |
| 88 | OmaAsus profile · `win11-d4a87942` | Partial | Active local profile and direct manual controls appear. Apply result accounting and Retry are inactive. | — |
| 89 | Compact Dashboard · `win11-2f93c40f` | Covered | Compact charts, separate power sources and both fan readings share the same samples. Unconfirmed RX draw is withheld. | G1 |
| 90 | Manual OS power mode and keyboard brightness · `win11-ea20ad06` | Partial | Manual OS buttons and brightness controls are visible, inactive and separate from the app profile. | — |
| 91 | Fan readings · `win11-90833ce4` | Covered | Both RPM rows appear. A measured zero is labeled stopped. First-time absence and sleeping devices are distinguishable. | X1 |
| 92 | One set of controls · `win11-847ad5f2` | Partial | Shared drafts and firmware preview, typed MHz, stable reflow and compact details. Hardware confirmation results, restart continuation and Retry remain deferred. | P1, Q2 |
| 93 | Shared profile settings · `win11-7a2504a9` | Covered | Both Settings views operate on the same saved settings. Clear and Undo propagated without changing the live store. | X2 |

## Shared behavior · 7

| No. | Requirement and ID | Scope | Review result | H006 |
| --- | --- | --- | --- | --- |
| 94 | Navigation and helper status · `shared-6c5bc5ad` | Covered | Both windows preserve ordered navigation and the Quick helper remains fixed. Covered windows, foregrounding, expansion and Quit were exercised in KWin. | Q3, Q1 |
| 95 | Hardware identity · `shared-3ff6c3a4` | Covered | Correct PCI identities and separate ASUS interfaces were used. Unavailable devices retain their identity. | — |
| 96 | Shared readings · `shared-08eead00` | Covered | Shared histories and per-source ages were checked. One acquisition per scheduled source, separate APU and graphics detail sampling and no extra sample on redraw. | X1, G3 |
| 97 | Applying changes · `shared-ed224096` | Partial | The common hardware writer, readback comparison and selective retry path are intentionally absent. | — |
| 98 | Profile application and OS power mode · `shared-9be64605` | Partial | Startup and reapply are separate and off. Manual OS mode remains independent of saved settings. | — |
| 99 | Failure handling · `shared-12d43ab2` | Partial | Individual read failures preserve working peers, cause and last-good age. Configuration errors remain visible in Dashboard and Sources as well as the editors. Hardware failure recovery awaits execution. | S2, X1 |
| 100 | Shared device access · `shared-da10503b` | Partial | The GUI uses the confirmed firmware pair and independent SAG indicator. Helper, CLI hardware parity and access policy need writer-stage testing. | — |
