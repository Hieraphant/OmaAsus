These paths were used for the graphics page: 
## SmartShift
# Check whether the driver exposes the APU SmartShift reading
[ -e /sys/bus/pci/devices/0000:03:00.0/smartshift_apu_power ] && echo "APU SmartShift interface present" || echo "APU SmartShift interface unavailable"

# Power shift toward each device as a percentage of its power limit. 0% means no shift toward that device.
/sys/bus/pci/devices/0000:03:00.0/smartshift_apu_power
/sys/bus/pci/devices/0000:03:00.0/smartshift_dgpu_power

## HYBRID/SAG
# Primary ASUS MUX read (1 = Hybrid, 0 = Ultimate)
cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode

# One-liner with label
[ "$(cat /sys/devices/platform/asus-nb-wmi/gpu_mux_mode)" = "1" ] && echo "Hybrid" || echo "Ultimate"

# 1 = iGPU drives panel (Hybrid), 0 = dGPU drives panel (Ultimate)
cat /sys/bus/pci/devices/0000:78:00.0/boot_vga

# other
for gpu in 0000:78:00.0 0000:03:00.0; do
  for panel in /sys/bus/pci/devices/"$gpu"/drm/card*/card*-eDP-*; do
    [ -d "$panel" ] || continue
    printf '%s  %s  %s  %s  %s\n' "$gpu" "${panel##*/}" \
      "$(cat "$panel/status" 2>/dev/null || echo unknown)" \
      "$(cat "$panel/enabled" 2>/dev/null || echo unknown)" \
      "$(cat "$panel/dpms" 2>/dev/null || echo unknown)"
  done
done

## Clocks/Voltage:
# iGPU shader/core clock:
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/freq1_input:400000000  
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/freq1_label:sclk 
Voltage CPU cores and integrated GPU (Radeon 680M):
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in0_input:1449  
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in0_label:vddgfx 
Northbridge / SoC voltage (VDDCR_SOC):
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in1_input:1064 
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/in1_label:vddnb 

# dGPU
dGPU shader/core clock:
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq1_input:997000000  
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq1_label:sclk  
dGPU VRAM memory clock:
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq2_input:96000000 
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/freq2_label:mclk 
The dGPU core voltage:
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/in0_input:655 
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/in0_label:vddgfx 

## PPT:
# iGPU
Total APU package power:
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/name:amdgpu
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/power1_input:28379000
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/power1_label:PPT

# dGPU
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/name:amdgpu
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_average:7000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap:120000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap_default:100000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap_max:120000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_cap_min:100000000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/power1_label:PPT

## Temps: 
# iGPU
edge  (die edge temperature for the iGPU):
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/temp1_input:43000
/sys/bus/pci/devices/0000:78:00.0/hwmon/hwmon*/temp1_label:edge

# dGPU
edge (GPU die average):
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_crit:100000 
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_crit_hyst:-273150
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_emergency:105000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_input:42000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp1_label:edge
junction (GPU hotspot):
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_crit:100000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_crit_hyst:-273150
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_emergency:105000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_input:43000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp2_label:junction
mem GDDR6 (VRAM):
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_crit:105000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_crit_hyst:-273150
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_emergency:110000
/sys/bus/pci/devices/0000:03:00.0/hwmon/hwmon*/temp3_input:62000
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
