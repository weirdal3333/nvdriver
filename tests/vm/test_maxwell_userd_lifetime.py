#!/usr/bin/env python3
"""Guard the Maxwell USERD/BAR1 teardown ordering used by headless GM200."""
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "src/nvidia/kernel/rmapi_node.rs"


class MaxwellUserdLifetimeTests(unittest.TestCase):
    def test_bar1_unbind_waits_for_confirmed_engine_retirement(self):
        source = SOURCE.read_text(encoding="utf-8")
        start = source.index("pub(crate) unsafe fn deactivate_runtime(")
        end = source.index(
            "/// Returns `true` when `pci` has neither an active live engine",
            start,
        )
        body = source[start:end]

        guard = re.search(r"if !retired\\s*\\{\\s*return Err\\(-5\\);\\s*\\}", body)
        self.assertIsNotNone(guard, "failed engine retirement must abort teardown")
        unbind = body.index("crate::evo_display::unregister_pre_gsp_display(gpu_id)")
        self.assertLess(
            guard.end(),
            unbind,
            "BAR1/USERD must remain installed while engine retirement is unconfirmed",
        )
        self.assertIn(
            "deactivate_runtime_gpu(gpu_id, &mut *ptr::addr_of_mut!(LIVE_ENGINES))",
            body,
            "the retirement result must come from the live engine teardown",
        )


if __name__ == "__main__":
    unittest.main()
