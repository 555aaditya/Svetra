/// The npm wrapper downloads the release whose tag is its own version, so the two must match.
#[test]
fn npm_package_version_matches_the_crate() {
    let pkg: serde_json::Value =
        serde_json::from_str(include_str!("../npm/package.json")).expect("npm/package.json");
    assert_eq!(pkg["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(pkg["name"], "svetra");
    assert_eq!(pkg["bin"]["svetra"], "bin/svetra.js");
}

/// The MCP registry checks that the published npm package names the same server as `server.json`,
/// and `server.json` must follow the package's version.
#[test]
fn mcp_registry_file_matches_the_npm_package() {
    let pkg: serde_json::Value =
        serde_json::from_str(include_str!("../npm/package.json")).expect("npm/package.json");
    let server: serde_json::Value =
        serde_json::from_str(include_str!("../server.json")).expect("server.json");
    assert_eq!(server["name"], pkg["mcpName"]);
    assert_eq!(server["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(server["packages"][0]["identifier"], pkg["name"]);
    assert_eq!(server["packages"][0]["version"], env!("CARGO_PKG_VERSION"));
}
