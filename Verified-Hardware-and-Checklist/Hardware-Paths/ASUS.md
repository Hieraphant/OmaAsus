# Fans

- Reading
/sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/fan1_input:2800
/sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/fan1_label:cpu_fan
/sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/fan2_input:2900
/sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/fan2_label:gpu_fan

- Writing:
1. CPU
`pwm1_auto_point*_pwm`
Y 1–8 (Curve point from lowest to highest)
0–255 Fan speed duty cycle (0 = Off • 255 = 100%)
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/pwm1_auto_pointY_pwm

`pwm1_auto_point*_temp` 
Y 1–8 (Curve point from lowest to highest)
0–100 Temperature threshold in Celsius
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/pwm1_auto_pointY_temp

2. GPU
`pwm2_auto_point*_pwm`
Y 1–8 (Curve point from lowest to highest)
0–255 Fan speed duty cycle (0 = Off • 255 = 100%)
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/pwm2_auto_pointY_pwm

`pwm2_auto_point*_temp` 
Y 1–8 (Curve point from lowest to highest)
0–100 Temperature threshold in Celsius
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/pwm2_auto_pointY_temp

- Activating
1. CPU

1 (activate) 2 (Disable/auto) 3 (factory reset)
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/pwm1_enable

2. GPU
1 (activate) 2 (Disable/auto) 3 (factory reset)
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/hwmon/hwmon*/pwm2_enable

# Keyboard Backlight (aura)

Variable	Values	Function
A (Persistence)	0, 1	0 = Temporary (until reboot) • 1 = Saved to firmware
B (Mode)	0, 1, 10	0 = Static • 1 = Breathing • 10 = Strobing
0 0 0 (Unused)	0 0 0	Ignored RGB placeholders
F (Speed)	0, 1, 2	0 = Slow • 1 = Medium • 2 = Fast

echo " A B 0 0 0 F" | sudo tee /sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight/kbd_rgb_mode


# panel_od

- Enable panel overdrive
echo 1 | sudo tee /sys/devices/platform/asus-nb-wmi/panel_od

- Disable panel overdrive
echo 0 | sudo tee /sys/devices/platform/asus-nb-wmi/panel_od

## ASUS GPU MODES 
# Integrated
ASUS Firmware Combination:
Mode 	dgpu_disable 	gpu_mux_mode 	Effect
Integrated 	1 	1 	iGPU only (dGPU disabled)
cat /sys/devices/platform/asus-nb-wmi/dgpu_disable 1
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode 1

- SAG On Impact:
Same: SAG has no dGPU to switch to.Identical to SAG OFF (1, 1). With dgpu_disable = 1, no active dGPU to switch scanout to.

- SAG off Impact:
iGPU only. The 680M drives the display and the RX 7700S is powered off/gated for maximum battery life.


# Ultimate
ASUS Firmware Combination:
Ultimate 	0 	0 	dGPU required (GPU MUX enabled)
cat /sys/devices/platform/asus-nb-wmi/dgpu_disable 0
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode 0

SAG On Impact:
Already on the direct-dGPU path, so little/no additional SAG benefit; it cannot provide Hybrid’s idle-power behavior while held in Ultimate.

SAG off Impact:
Static **Ultimate** Direct dGPU scanout. Display is hard-wired to the RX 7700S with zero frame-copy overhead, maximum FPS/lowest latency, and highest idle power draw.

# Hybrid
ASUS Firmware Combination:
Hybrid 	0 	1 	Dynamic GPU switching (Optimus)
cat /sys/devices/platform/asus-nb-wmi/dgpu_disable 0
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode 1

SAG On Impact:
On a supported OS/driver, may switch to direct dGPU scanout for demanding work and back to iGPU for low-load use—potentially better gaming latency/performance than fixed Hybrid and lower idle draw than fixed Ultimate. This is where SAG can matter.

SAG off Impact:
Not idea. Static **iGPU** Fixed iGPU scanout + offload copy. The 680M iGPU drives the internal panel; the RX 7700S renders via DRI_PRIME=1 and copies frames across PCIe to the iGPU framebuffer, adding latency and frame-copy overhead.


## Thermal Throttle/power profiles
- THERMAL THROTTLE and power_profiles are exact duplicates in differenct locations. Changing one changes the other. 
quiet=2, Silent 
balanced=0, Balanced 
performance= 1, Turbo
- values: 0 = Balanced (Default) | 1 = Turbo | 2 = Silent
cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy

- values: quiet balanced performance
cat /sys/firmware/acpi/platform_profile_choices




