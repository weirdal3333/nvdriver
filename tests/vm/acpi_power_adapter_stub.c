// SPDX-License-Identifier: MIT
/*
 * The EDU guest module does not exercise ACPI or notebook power-source
 * notifications. rmapi_node.c still reports the optional NVPCF capability,
 * so provide the conservative "not present" result for this isolated harness.
 */
#include "acpi_power_adapter.h"

bool nv_rs_acpi_nvpcf_present(void)
{
    return false;
}
