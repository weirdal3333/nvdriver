/* SPDX-License-Identifier: MIT */
#ifndef NV_RS_PCI_DRIVER_H
#define NV_RS_PCI_DRIVER_H
int nv_rs_pci_driver_register(void);
void nv_rs_pci_driver_unregister(void);
void nv_rs_pci_notify_boot_ended(void);

/* Read-only module parameters consumed by the Rust GM200 clock policy. */
unsigned int nv_rs_gm200_core_clock_mode(void);
unsigned int nv_rs_gm200_gpc_khz(void);
#endif
