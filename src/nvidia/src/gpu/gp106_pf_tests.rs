#[test]
#[ignore = "run tools/gp106/check.sh pf-cpu"]
fn gp106_complete_native_cpu_constructors_and_architecture() {
    let profile = Profile::from_normal_pci(&PciSelection {
        boot42: 0x136a1000,
        boot4: 0,
        virtualization_8f020: None,
        linux_is_virtfn: false,
    })
    .unwrap();
    for case in 0..8u32 {
        let mut b = Backend {
            gpu: vec![0xa7; GPU_BYTES],
            arena: vec![if case < 4 { 0xa5 } else { 0 }; 0xcc],
            next: BASE + 0x10000,
            allocations: 0,
            fail: [0, 1, 99, 99][case as usize % 4],
            diagnostic: false,
        };
        let identity = Identity {
            word_c9c: case,
            word_ca8: case * 17,
            owner_9d0: BASE + 0x30000,
            uuid: if case & 2 != 0 {
                Some(core::array::from_fn(|i| (case + i as u32) as u8))
            } else {
                None
            },
        };
        let result = construct(&mut b, NonZeroU64::new(BASE).unwrap(), profile, &identity).unwrap();
        assert_eq!(matches!(result, Outcome::Constructed(_)), case % 4 >= 2);
        assert_eq!(b.allocations, if case % 4 == 0 { 1 } else { 2 });
        let original = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(std::format!("../../target/gp106-pf-cpu/pf-{case}.bin")),
        )
        .unwrap();
        b.gpu.extend_from_slice(&b.arena);
        let first_diff = b
            .gpu
            .iter()
            .zip(original.iter())
            .position(|(actual, expected)| actual != expected)
            .unwrap_or_else(|| b.gpu.len().min(original.len()));
        assert_eq!(
            b.gpu,
            original,
            "case {case}: first difference at {first_diff:#x}; Rust={:?}, native={:?}",
            b.gpu.get(first_diff..first_diff.saturating_add(16).min(b.gpu.len())),
            original.get(first_diff..first_diff.saturating_add(16).min(original.len())),
        );
    }
    let arch = crate::gpu::gpu_arch::Architecture::construct(
        NonZeroU64::new(BASE + 0x30000).unwrap(),
        crate::gpu::gpu_arch::Key {
            architecture: 0x13,
            implementation: 6,
            hidrev: 0,
            tegra_type: 0,
        },
    )
    .unwrap();
    let original = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/gp106-pf-cpu/arch.bin"),
    )
    .unwrap();
    assert_eq!(arch.image().as_slice(), original);
    assert_eq!(arch.method_value(0x68), Ok(0x2f));
    for at in [0x70, 0x78, 0x80] {
        assert_eq!(arch.method_value(at), Ok(0));
    }
}
