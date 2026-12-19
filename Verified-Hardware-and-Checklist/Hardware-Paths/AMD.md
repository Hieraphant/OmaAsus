### SAG
SAG (Smart Access Graphics — BIOS AMD A+A)

Controls dynamic display MUX switching between the Radeon 680M (0000:78:00.0) and RX 7700S (0000:03:00.0) without a reboot.
• SAG OFF + Hybrid (gpu_mux_mode = 1): Disables dynamic MUX switching. The internal panel stays fixed on the 680M iGPU; dGPU workloads render on the RX 7700S and pass frames through the iGPU (PRIME offload) until you manually switch gpu_mux_mode and reboot.
• SAG OFF + Ultimate (gpu_mux_mode = 0): No functional change. The internal panel is already hard-wired directly to the RX 7700S (boot_vga = 1).

• Ultimate / dGPU Mode (gpu_mux_mode = 0): Leave 0000:78:00.0 (680M iGPU) on auto. Writing non-auto DPM/profile states to the iGPU while the RX 7700S drives the display can trigger an amdgpu ring timeout and dm_suspend deadlock. Only change power_dpm_force_performance_level on 0000:03:00.0 (RX 7700S).
• Hybrid Mode (gpu_mux_mode = 1): Both GPUs can be tuned, but changing 0000:78:00.0 also scales shared APU fabric/SoC clocks (affecting CPU memory performance and PRIME frame handoffs).

### i/dGPU

# DGPU only

- Power
100000000-120000000
echo * | sudo tee /sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap

# power_dpm*
RX 7700S (dGPU)
echo * | sudo tee /sys/bus/pci/devices/0000:03:00.0/*
Radeon 680M (iGPU)
echo * | sudo tee /sys/bus/pci/devices/0000:78:00.0/*

`power_dpm_force_performance_level`
- auto, low, high, profile_standard, profile_min_sclk, profile_min_mclk, profile_peak
echo * | sudo tee /sys/bus/pci/devices/0000:78:00.0/power_dpm_force_performance_level
echo * | sudo tee /sys/bus/pci/devices/0000:03:00.0/power_dpm_force_performance_level

- Behaviours and interactions:

`auto`, `high`, and `low` are the three main option:

| iGPU — Radeon 680M | dGPU — RX 7700S | Combined behaviour |
| --- | --- | --- |
| **auto** | **auto** | Both adjust to demand. General everyday default. |
| **auto** | **low** | iGPU adjusts normally; dGPU performance is restricted while active. Lower active clocks do not guarantee better idle battery life. |
| **auto** | **high** | iGPU adjusts normally; dGPU requests maximum performance. Useful when dGPU clock scaling is limiting the workload. |
| **low** | **auto** | Restricts iGPU graphics and shared fabric/SoC clocks; can affect CPU memory-sensitive work and desktop presentation. dGPU adjusts normally. |
| **low** | **low** | Restricts both GPUs, including the iGPU’s shared fabric/SoC domains. Can reduce CPU, desktop and GPU workload performance. |
| **low** | **high** | dGPU requests maximum performance, while restricted iGPU/fabric clocks can limit CPU work or frame presentation through the iGPU. |
| **high** | **auto** | Raises iGPU graphics and fabric/SoC clock targets. Can increase APU consumption and reduce CPU boost headroom when package power or cooling is limiting. |
| **high** | **low** | Raises iGPU/fabric targets while restricting dGPU performance. Retains the potential APU power tradeoff above. |
| **high** | **high** | Both request maximum performance. Can increase power and heat, with CPU boost affected when shared power or cooling limits are reached. |

`profile_standard`, `profile_min_sclk`, `profile_min_mclk`, `profile_peak`

| iGPU — Radeon 680M | dGPU — RX 7700S | Combined behaviour |
|---|---|---|
| `profile_standard` | `profile_standard` | Both GPUs request their own fixed profiling clocks. |
| `profile_standard` | `profile_min_sclk` | The 680M uses standard profiling clocks. The 7700S requests minimum core clock. |
| `profile_standard` | `profile_min_mclk` | The 680M uses standard profiling clocks. The 7700S requests minimum VRAM clock. |
| `profile_standard` | `profile_peak` | The 680M uses standard profiling clocks. The 7700S requests peak core and VRAM clocks. |
| `profile_min_sclk` | `profile_standard` | The 680M requests minimum core clock. The 7700S uses standard profiling clocks. |
| `profile_min_sclk` | `profile_min_sclk` | Both GPUs request their minimum core clocks. |
| `profile_min_sclk` | `profile_min_mclk` | The 680M requests minimum core clock. The 7700S requests minimum VRAM clock. |
| `profile_min_sclk` | `profile_peak` | The 680M requests minimum fabric clock (500 MHz in your table), while the 7700S requests peak core and VRAM clocks. The low fabric clock can limit memory-intensive CPU work. It may also slow frame handoffs when the 7700S renders and the 680M drives the display. Direct output from the 7700S bypasses that handoff. |
| `profile_min_mclk` | `profile_standard` | The 680M requests minimum fabric clock. The 7700S uses standard profiling clocks. |
| `profile_min_mclk` | `profile_min_sclk` | The 680M requests minimum fabric clock. The 7700S requests minimum core clock. |
| `profile_min_mclk` | `profile_min_mclk` | The 680M requests minimum fabric clock. The 7700S requests minimum VRAM clock. |
| `profile_min_mclk` | `profile_peak` | The 680M requests 2200 MHz core, 1800 MHz fabric, and 1200 MHz SoC based on your reported maxima. The 7700S requests peak core and VRAM clocks. Under sustained CPU and GPU load, higher APU power use can leave less room for CPU boost if a power or thermal limit is reached. |
| `profile_peak` | `profile_standard` | The 680M requests peak core, fabric, and SoC clocks. The 7700S uses standard profiling clocks. |
| `profile_peak` | `profile_min_sclk` | The 680M requests peak core, fabric, and SoC clocks. The 7700S requests minimum core clock. |
| `profile_peak` | `profile_min_mclk` | The 680M requests peak core, fabric, and SoC clocks. The 7700S requests minimum VRAM clock. |
| `profile_peak` | `profile_peak` | The 680M requests peak core, fabric, and SoC clocks. The 7700S requests peak core and VRAM clocks. |

### Cpu 

## amd-pstate-epp 
echo *| sudo tee /sys/devices/system/cpu/cpu*/cpufreq/*

`scaling_governor`
- performance | powersave
echo * | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor

`boost`
- 0 (Disabled - locks max clock to 3.2GHz base) | 1 (Enabled - boosts to 4.75GHz)
echo * | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/boost

`energy_performance_preference`
(Scaling scaling_governor must be set to 'echo powersave | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/scaling_governor'):
- default | performance | balance_performance | balance_power | power
echo * | sudo tee /sys/devices/system/cpu/cpu*/cpufreq/energy_performance_preference

### ryzenadj 

## Accepted Writes

- Active STAPM 
Sustained Power Platform limit
--stapm-limit=<u32> Sustained Power Limit  - STAPM LIMIT (mW)

 - Active PPT Fast Limit 
Short boost Power Limit
--fast-limit=<u32>  Actual Power Limit   - PPT LIMIT FAST (mW)

- Active PPT slow Limit 
Long duration package power
--slow-limit=<u32>  Average Power Limit  - PPT LIMIT SLOW (mW)

- Active Slow Time 
Time window for slow limit
--slow-time=<u32>   Slow PPT Constant Time (s)

- Active STAPM Time 
Time window for STAPM behavior
--stapm-time=<u32>  STAPM constant time (s)

- Active Tctl Temp 
thermal control target
--tctl-temp=<u32>   Tctl Temperature Limit (degree C)

- Apu Slow Limit 
APU specific slow power limit
--apu-slow-limit=<u32>  APU PPT Slow Power limit for A+A dGPU platform - PPT LIMIT APU (mW)

- Active Skin Temp Limit
skin control threshold
--skin-temp-limit=<u32> Skin Temperature Power Limit (mW)

- Active Apu Skin Temp 
APU skin temperature target
--apu-skin-temp=<u32>   APU Skin Temperature Limit  - STT LIMIT APU (degree C)

- Active dGPU Skin Temp DGPU 
skin temperature target
--dgpu-skin-temp=<u32>  dGPU Skin Temperature Limit   - STT LIMIT dGPU (degree C)

- Active VRM Current  
CPU VRM current limit
--vrm-current=<u32> VRM Current Limit    - TDC LIMIT VDD (mA)

- Active VRMSoC Current 
SOC VRM current limit
--vrmsoc-current=<u32>   VRM SoC Current Limit  - TDC LIMIT SoC (mA)

- Active VRM Max 
Current Maximum CPU VRM peak current
--vrmmax-current=<u32>   VRM Maximum Current Limit   - EDC LIMIT VDD (mA)

- Active VRMSoC Max Current 
Maximum SOC VRM peak current
--vrmsocmax-current=<u32>  VRM SoC Maximum Current Limit - EDC LIMIT SoC (mA)

- Prochot deassertion
Controls how quickly power limits recover after PROCHOT (thermal or VRM throttling) clears.	Supported. Lower values (e.g., 2 to 20) speed up clock recovery after a brief throttle spike; higher values enforce tighter, slower recovery.
-y, --prochot-deassertion-ramp=<u32>  Ramp Time After Prochot is Deasserted: limit power based on value, higher values does apply tighter limits after prochot is over

--power-saving                        Hidden options to improve power efficiency (is set when AC unplugged): behavior depends on CPU generation, Device and Manufacture
--max-performance                     Hidden options to improve performance (is set when AC plugged in): behavior depends on CPU generation, Device and Manufacture

## Reads

# reads (ryzenadj -i)
* VALUE is live telemetry
* LIMIT is the active writes

--stapm-limit
STAPM LIMIT
STAPM VALUE
--fast-limit
PPT LIMIT FAST     
PPT VALUE FAST
--slow-limit
PPT LIMIT SLOW
PPT VALUE SLOW
--apu-slow-limit
PPT LIMIT APU
PPT VALUE APU
--vrm-current
TDC LIMIT VDD
TDC VALUE VDD
--vrmsoc-current 
TDC LIMIT SOC
TDC VALUE SOC
--vrmmax-current
EDC LIMIT VDD
EDC VALUE VDD
--vrmsocmax-current
EDC LIMIT SOC    
EDC VALUE SOC
--tctl-temp
THM LIMIT CORE 
THM VALUE CORE 
--apu-skin-temp
STT LIMIT APU
STT VALUE APU
--dgpu-skin-temp
STT LIMIT dGPU
STT VALUE dGPU

# Non-standard telemetry reads (no limit read available, telemetry is absent from ryzenadj -i)
- `SlowPPTTimeConst` (`--slow-time`, s): `--dump-table` offset `0x0A84` (`f32` s, default `5.000`) or SMN PMF opcode `0x0E` (`u32` s, default `5`)
sudo ryzenadj --dump-table | grep -E '0x0A84'
- `StapmTimeConst` (`--stapm-time`, s): `--dump-table` offset `0x0A80` (`f32` s) or SMN PMF opcode `0x0C` (`u32` s); locked at `1` (`1.000` s) while STT is active (`--stapm-time` writes accepted by SMU without effect)
sudo ryzenadj --dump-table | grep -E '0x0A80'
- `STT_MIN_LIMIT` (`--skin-temp-limit`, mW): SMN PMF mailbox (`MSG=0x03B10A18`, `ARG=0x03B10A58`, `RSP=0x03B10A78`), opcode `0x1F` (`u32` mW; absent from `--dump-table`)
/usr/bin/printf '\x78\x0a\xb1\x03\x00\x00\x00\x00' | sudo tee /sys/kernel/ryzen_smu_drv/smn >/dev/null
/usr/bin/printf '\x58\x0a\xb1\x03\x00\x00\x00\x00' | sudo tee /sys/kernel/ryzen_smu_drv/smn >/dev/null
/usr/bin/printf '\x18\x0a\xb1\x03\x1f\x00\x00\x00' | sudo tee /sys/kernel/ryzen_smu_drv/smn >/dev/null
/usr/bin/printf '\x78\x0a\xb1\x03' | sudo tee /sys/kernel/ryzen_smu_drv/smn >/dev/null
[ "$(sudo od -An -tu4 -N4 /sys/kernel/ryzen_smu_drv/smn)" -eq 1 ] && /usr/bin/printf '\x58\x0a\xb1\x03' | sudo tee /sys/kernel/ryzen_smu_drv/smn >/dev/null && sudo od -An -tu4 -N4 /sys/kernel/ryzen_smu_drv/smn

# Values that currently can't be read for last write or telemetry
| CCLK Boost SETPOINT |       nan | power-saving /     |
| CCLK BUSY VALUE     |       nan | max-performance    |
- `--prochot-deassertion-ramp`
