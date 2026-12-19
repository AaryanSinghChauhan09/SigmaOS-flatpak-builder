// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use flatpak_builder::{parse_json, parse_manifest, validate};

#[test]
fn parse_and_validate_minimal_manifest() {
    // Arrange
    let manifest_json = r#"{
        "app-id": "org.sigmaos.Demo",
        "runtime": "org.freedesktop.Platform",
        "runtime-version": "24.08",
        "sdk": "org.freedesktop.Sdk",
        "command": "sigma-demo",
        "modules": []
    }"#;

    // Act
    let parsed_json = parse_json(manifest_json).expect("parse json");
    let manifest = parse_manifest(manifest_json).expect("parse manifest");
    let _issues = validate(&manifest);

    // Assert
    assert!(matches!(parsed_json, flatpak_builder::Json::Obj(_)));
    assert_eq!(manifest.app_id, "org.sigmaos.Demo");
}
