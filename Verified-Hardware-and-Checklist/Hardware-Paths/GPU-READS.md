# Panel Overdrive
values:0,1 (0=Disable, 1=Enable)
cat /sys/devices/platform/asus-nb-wmi/panel_od

### SAG + ASUS GPU MODES

## Reading Sag Values
- 0, 1 (0=OFF 1=ON)
od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/AsusAmdAaSag-*

- 00, 01 (00=OFF 01=ON) 
xxd -p -s4 -l1 /sys/firmware/efi/efivars/AsusAmdAaSag-*

## ASUS MODE 
# Integrated
ASUS Firmware Combination:
Mode 	dgpu_disable 	gpu_mux_mode 	Effect
Integrated 	1 	1 	iGPU only (dGPU disabled)
cat /sys/devices/platform/asus-nb-wmi/dgpu_disable 1
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode 1

# Ultimate
ASUS Firmware Combination:
Ultimate 	0 	0 	dGPU required (GPU MUX enabled)
cat /sys/devices/platform/asus-nb-wmi/dgpu_disable 0
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode 0

# Hybrid
ASUS Firmware Combination:
Hybrid 	0 	1 	Dynamic GPU switching (Optimus)
cat /sys/devices/platform/asus-nb-wmi/dgpu_disable 0
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode 1

# Thermal Throttle/power profiles
- THERMAL THROTTLE and power_profiles are exact duplicates in differenct locations. Changing one changes the other. 
quiet=2, Silent 
balanced=0, Balanced 
performance= 1, Turbo
- values: 0 = Balanced (Default) | 1 = Turbo | 2 = Silent
cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy

- values: quiet balanced performance
cat /sys/firmware/acpi/platform_profile_choices


### These paths were used for the graphics page: 

## Clocks/Voltage:
# iGPU shader/core clock:
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/freq1_input
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/freq1_label:sclk 
Voltage CPU cores and integrated GPU (Radeon 680M):
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in0_input
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in0_label:vddgfx 
Northbridge / SoC voltage (VDDCR_SOC):
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in1_input
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in1_label:vddnb 

# dGPU
dGPU shader/core clock:
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq1_input
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq1_label:sclk
dGPU VRAM memory clock:
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq2_input
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq2_label:mclk 
The dGPU core voltage:
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/in0_input
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/in0_label:vddgfx 

## PPT:
# iGPU
Total APU package power:
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/name:amdgpu
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/power1_input
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/power1_label:PPT

# dGPU
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/name:amdgpu
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_average:7000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap_default:100000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap_max:120000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap_min:100000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_label:PPT

## Temps: 
# iGPU
edge  (die edge temperature for the iGPU):
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/temp1_input
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/temp1_label:edge

# dGPU
edge (GPU die average):
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_crit
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_crit_hyst
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_emergency
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_input
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_label:edge
junction (GPU hotspot):
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_crit
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_crit_hyst
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_emergency
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_input
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_label:junction
mem GDDR6 (VRAM):
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_crit
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_crit_hyst
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_emergency
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_input
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_label:mem

## pp_dpm
# dGPU 
/sys/bus/pci/devices/0000:03:00.0/pp_dpm_sclk
/sys/bus/pci/devices/0000:03:00.0/pp_dpm_mclk
/sys/bus/pci/devices/0000:03:00.0/pp_dpm_socclk
/sys/bus/pci/devices/0000:03:00.0/pp_dpm_fclk
/sys/bus/pci/devices/0000:03:00.0/pp_dpm_dclk
/sys/bus/pci/devices/0000:03:00.0/pp_dpm_vclk

# iGPU
/sys/bus/pci/devices/0000:78:00.0/pp_od_clk_voltage
/sys/bus/pci/devices/0000:78:00.0/pp_dpm_sclk
/sys/bus/pci/devices/0000:78:00.0/pp_dpm_mclk
/sys/bus/pci/devices/0000:78:00.0/pp_dpm_socclk
/sys/bus/pci/devices/0000:78:00.0/pp_dpm_fclk
/sys/bus/pci/devices/0000:78:00.0/pp_dpm_dclk
/sys/bus/pci/devices/0000:78:00.0/pp_dpm_vclk

## Link Speed 
# dGPU 
/sys/bus/pci/devices/0000:03:00.0/current_link_speed
/sys/bus/pci/devices/0000:03:00.0/current_link_width
/sys/bus/pci/devices/0000:03:00.0/max_link_speed
/sys/bus/pci/devices/0000:03:00.0/max_link_width

# iGPU
/sys/bus/pci/devices/0000:78:00.0/current_link_speed
/sys/bus/pci/devices/0000:78:00.0/current_link_width
/sys/bus/pci/devices/0000:78:00.0/max_link_speed
/sys/bus/pci/devices/0000:78:00.0/max_link_width

## MEM

# dGPU
/sys/bus/pci/devices/0000:03:00.0/gpu_busy_percent
/sys/bus/pci/devices/0000:03:00.0/mem_busy_percent
/sys/bus/pci/devices/0000:03:00.0/mem_info_gtt_total
/sys/bus/pci/devices/0000:03:00.0/mem_info_gtt_used
/sys/bus/pci/devices/0000:03:00.0/mem_info_vis_vram_total
/sys/bus/pci/devices/0000:03:00.0/mem_info_vis_vram_used
/sys/bus/pci/devices/0000:03:00.0/mem_info_vram_total
/sys/bus/pci/devices/0000:03:00.0/mem_info_vram_used
/sys/bus/pci/devices/0000:03:00.0/mem_info_vram_vendor

# iGPU
/sys/bus/pci/devices/0000:78:00.0/gpu_busy_percent
/sys/bus/pci/devices/0000:78:00.0/mem_info_gtt_total
/sys/bus/pci/devices/0000:78:00.0/mem_info_gtt_used
/sys/bus/pci/devices/0000:78:00.0/mem_info_vis_vram_total
/sys/bus/pci/devices/0000:78:00.0/mem_info_vis_vram_used
/sys/bus/pci/devices/0000:78:00.0/mem_info_vram_total
/sys/bus/pci/devices/0000:78:00.0/mem_info_vram_used


## Other:
# dGPU
D3cold permission (1 = allowed, 0 = blocked). The current power state is reported separately.
/sys/bus/pci/devices/0000:03:00.0/d3cold_allowed
VCN (Video Core Next) utilization:
/sys/bus/pci/devices/0000:03:00.0/vcn_busy_percent

# iGPU
D3cold permission (1 = allowed, 0 = blocked). The current power state is reported separately.
/sys/bus/pci/devices/0000:78:00.0/d3cold_allowed
VCN (Video Core Next) utilization:
/sys/bus/pci/devices/0000:78:00.0/vcn_busy_percent
