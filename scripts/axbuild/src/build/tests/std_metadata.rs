use super::*;

#[test]
fn std_build_does_not_auto_enable_app_arceos_feature() {
    let metadata = repo_metadata();
    let root = tempfile::tempdir().unwrap();
    for target in ["x86_64-unknown-none", crate::context::ARCEOS_RISCV32_TARGET] {
        let cargo = into_prepared_base_cargo_config_with_metadata(
            CommonConfig::default(),
            "arceos-helloworld",
            target,
            &metadata,
            root.path(),
            default_runtime(),
        )
        .unwrap();

        assert!(!cargo.features.contains(&"arceos".to_string()));
        assert_eq!(cargo.env["AX_TARGET"], target);
    }
}
