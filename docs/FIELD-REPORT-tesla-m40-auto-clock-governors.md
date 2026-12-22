# Tesla M40 automatic clock-governor field report

**Date:** 2026-12-22  
**Evidence:** live physical silicon (`[O]`)  
**Scope:** one Tesla M40 24 GB on one host. This is an experimental field report, not a claim that the governors are present in upstream `master`.

The test driver was an experimental integration tree (`edbe608fa26cbed169705bd885f2df998e800ceb`), not the upstream `master` revision. The automatic governors remain opt-in and default-off in that tree. This report records hardware behavior only; it does not propose importing the experimental PMU or clock-programming code as-is. GM200 MCLK sequencing is being developed separately in [#859](https://github.com/nvdriver/nvdriver/issues/859), with related PLL groundwork in [#1753](https://github.com/nvdriver/nvdriver/pull/1753).

## Test system

- GPU: Tesla M40 24 GB, GM200, PCI ID `10de:17fd`, host PCI address `0000:12:00.0`
- Host: Proxmox VE 9.2.21
- Kernel: `7.0.14-25-pve`
- NVIDIA userspace: `580.178.04`
- CUDA: 12.9; benchmark built for `sm_52`

## Configuration

The simultaneous auto-clock test used the following effective settings (unrelated device-selection values omitted):

```text
runtime_engines=1
maxwell_devinit=2
gm200_core_clock=2
gm200_core_clock_auto=1
gm200_gpc_khz=810000 (then 1012500)
gm200_core_clock_idle_ms=2000
gm200_gpc_allow_vf_max=0
gm200_p0_vid=0
gm200_gpio6=0
gm200_napll=0
gm200_oc_n=0
gm200_dvfs0_ov=0
gm200_memclk_mhz=0
gm200_memclk_auto=1
gm200_memclk_idle_ms=2000
gm200_pmu_script_test=0
gm200_memclk_probe=0
```

No voltage/VID override, GPIO6 test mode, VF-max override, NAPLL, OC coefficient, or DVFS override was enabled. The two governors are independent opt-ins; this report does not recommend enabling them by default.

## Memory-clock governor

With `gm200_memclk_auto=1` and `gm200_memclk_mhz=0`:

- Idle baseline: **405 MHz MCLK**.
- During CUDA load: **3004 MHz MCLK**.
- After a continuous valid idle period: returned to **405 MHz** after the configured 2-second idle interval.
- CUDA 12.9 bandwidth test: **PASS**, 1 GiB buffer, 300 iterations, verification enabled.
  - Write: **105.87 GB/s**
  - Read: **117.41 GB/s**
  - Copy: **101.27 GB/s**

These are results from this test's benchmark invocation; they are not presented as a stock-driver comparison.

## Core-clock governor at 810 MHz

With `gm200_core_clock=2`, `gm200_core_clock_auto=1`, and `gm200_gpc_khz=810000`, an XMRig GPU workload produced the following observed behavior:

| State | Graphics clock | Memory clock | GPU utilization | Temperature | P-state |
|---|---:|---:|---:|---:|---|
| Idle | 324 MHz | 405 MHz | 0% | 31–32 °C | P8 |
| XMRig load | **810 MHz** | **3004 MHz** | 87–99% | up to 38 °C | P0 |
| After workload | 324 MHz | 405 MHz | 0% | 36–37 °C | P8 |

After the workload stopped, both clocks returned to their idle values within the configured idle interval. This exercised both upshift and restore behavior.

The core-governor startup diagnostic was:

```text
bringup note 4c4702c0 00020001
```

This diagnostic indicates the mode-2 automatic core-governor candidate was accepted during startup.

## Core-clock governor at 1,012.5 MHz

The same automatic mode was also run with `gm200_gpc_khz=1012500`. The operator reported a successful XMRig run. The complete numeric clock-monitoring excerpt for that run was not archived with this report, so it is recorded as an operator-confirmed run rather than a preserved peak-clock trace.

A separate request for 1,112 MHz did not boost and emitted generic diagnostic `4c4708d4 80000003`. That code does not identify the rejected preflight condition; this report does not attribute the rejection to voltage.

## Activity-sampling behavior

The experimental revision used the existing PTOP/FIFO engine-discovery interface and treated invalid samples as unknown, never as idle. For M40, PTOP entries classified as `ENG_INVALID` (`0xb33b1500`) were skipped only in the M40 activity scan. The governor required a continuous period of valid idle samples before downshifting and re-sampled at the downshift boundary.

The activity sources do not establish coverage for arbitrary CPU BAR1 traffic or peer-to-peer DMA that bypasses the driver's tracked engine queues. Those workload classes were not validated.

## Limitations

- One physical M40, one host/kernel, one experimental source tree, and short workloads.
- The 810 MHz core run has preserved telemetry. The 1,012.5 MHz run is operator-confirmed but lacks a complete numeric trace.
- Higher core targets, extended thermal/ECC soak, cross-board repeatability, and other Maxwell GPUs were not tested.
- Arbitrary CPU BAR1 and untracked peer-to-peer DMA activity were not tested.
- No voltage or PWM writes were used in these automatic-governor tests.

The automatic governors should remain default-off until the implementation is reviewed against the current upstream GM200 clock/PMU work, and additional hardware validation is available. In particular, the memory-switch implementation should be reconciled with the latest findings and test results on [#859](https://github.com/nvdriver/nvdriver/issues/859) before any upstream code proposal.
