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

# dGPU Switch 
- Disable the discrete GPU (switches to integrated graphics only)
echo 1 | sudo tee /sys/devices/platform/asus-nb-wmi/dgpu_disable

- Enable the discrete GPU
echo 0 | sudo tee /sys/devices/platform/asus-nb-wmi/dgpu_disable

# Mux
- Switch to Dedicated GPU mode (bypasses iGPU for higher FPS; requires reboot)
echo 0 | sudo tee /sys/devices/platform/asus-nb-wmi/gpu_mux_mode

- Switch to Hybrid / Optimus mode (allows dGPU power-off for battery life; requires reboot)
echo 1 | sudo tee /sys/devices/platform/asus-nb-wmi/gpu_mux_mode



# Unnecessary for writing, handled by OS
- The actual power profiles on the operating system are equal to these (no manual writes required): 
0 = Balanced (Default) | 1 = Turbo | 2 = Silent
echo * | sudo tee /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy




