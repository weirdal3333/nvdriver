/* SPDX-License-Identifier: MIT */
#ifndef NV_RS_PCI_DRIVER_H
#define NV_RS_PCI_DRIVER_H
#include <linux/types.h>
int nv_rs_pci_driver_register(void);
void nv_rs_pci_driver_unregister(void);
void nv_rs_pci_notify_boot_ended(void);

/* Read-only module parameters consumed by the Rust GM200/M40 clock policy. */
unsigned int nv_rs_gm200_core_clock_mode(void);
unsigned int nv_rs_gm200_gpc_khz(void);
bool nv_rs_gm200_core_clock_auto(void);
unsigned int nv_rs_gm200_core_clock_idle_ms(void);
bool nv_rs_gm200_memclk_auto(void);
unsigned int nv_rs_gm200_memclk_mhz(void);
unsigned int nv_rs_gm200_memclk_idle_ms(void);
unsigned int nv_rs_gm200_p0_hub(void);
unsigned int nv_rs_gm200_hub2(void);
#endif
