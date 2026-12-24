#!/usr/bin/env python3
"""Guard the Maxwell USERD/BAR1 teardown ordering used by headless GM200."""
from pathlib import Path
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

        guard = body.index("if !retired")
        self.assertIn("return Err(-5);", body[guard:guard + 100])
        unbind = body.index("crate::evo_display::unregister_pre_gsp_display(gpu_id)")
        self.assertLess(
            guard,
            unbind,
            "EVO teardown must not run while engine retirement is unconfirmed",
        )
        self.assertIn(
            "deactivate_runtime_gpu(gpu_id, &mut *ptr::addr_of_mut!(LIVE_ENGINES))",
            body,
            "the retirement result must come from the live engine teardown",
        )

    def test_shared_userd_bar1_is_not_restored_before_fifo_quiescence(self):
        engine = (ROOT / "src/nvidia/kernel/rmapi_engine.rs").read_text(encoding="utf-8")
        start = engine.index("pub fn deactivate(&mut self) -> bool")
        end = engine.index("/// Clears one GV100 hardware PCIe P2P Mailbox", start)
        body = engine[start:end]

        quiesced = body.index("let quiesced = runlist_clean && gr_idle_clean")
        guard = body.index("let bar1_clean = if shared_userd_bar1 && !quiesced")
        restore = body.index("match self.restore_pascal_userd_bar1()", guard)
        self.assertLess(
            quiesced,
            guard,
            "BAR1 teardown must be conditioned on confirmed FIFO/runlist/GR quiescence",
        )
        self.assertLess(
            guard,
            restore,
            "a shared USERD binding must be retained rather than restored before quiescence",
        )
        self.assertIn(
            ".is_some_and(|binding| binding.keep_bar1_block)",
            body[guard - 500:guard],
            "only the shared Maxwell USERD/EVO BAR1 binding needs this hold",
        )

        retry_start = engine.index("fn retry_retirement(&mut self, pci: *mut c_void)")
        retry_end = engine.index("pub fn deactivate(&mut self) -> bool", retry_start)
        retry = engine[retry_start:retry_end]
        self.assertIn("self.has_pascal_userd_bar1()", retry)
        self.assertIn("self.deactivate()", retry)


if __name__ == "__main__":
    unittest.main()
