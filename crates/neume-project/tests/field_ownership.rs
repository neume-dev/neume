//! Executable boundary contract for the project artifacts that meet at resolution.
//!
//! This test intentionally reads the owner sources without depending on their
//! crates. It keeps `neume-project` metadata-only while making schema drift fail
//! visibly when an owner absorbs another artifact's authority.

use std::collections::BTreeMap;

const PROJECT_MODEL: &str = include_str!("../src/model.rs");
const COMPONENT_CONTRACT: &str = include_str!("../../neume-ext-contract/src/lib.rs");
const DEVICE_PROFILE: &str = include_str!("../../neume-devices/src/profile.rs");
const AUDIO_PROFILE_OWNER: &str = include_str!("../../neume-rt/src/audio_profile.rs");
const LIVE_PROJECT: &str = include_str!("../../neume-live/src/project.rs");
const PROJECT_MANIFEST: &str = include_str!("../Cargo.toml");
const LIVE_MANIFEST: &str = include_str!("../../neume-live/Cargo.toml");
const CLI_MANIFEST: &str = include_str!("../../neume-cli/Cargo.toml");

fn struct_body<'a>(source: &'a str, name: &str) -> &'a str {
    let marker = format!("pub struct {name} {{");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("missing owner witness `{name}`"));
    let rest = &source[start + marker.len()..];
    let end = rest
        .find("\n}")
        .unwrap_or_else(|| panic!("unterminated owner witness `{name}`"));
    &rest[..end]
}

fn assert_fields(source: &str, owner: &str, fields: &[&str]) {
    for field in fields {
        assert!(
            source.contains(&format!("pub {field}:")),
            "{owner} no longer owns expected field `{field}`"
        );
    }
}

fn assert_absent(source: &str, owner: &str, fields: &[&str]) {
    for field in fields {
        assert!(
            !source.contains(&format!("pub {field}:")),
            "{owner} must not absorb field `{field}`"
        );
    }
}

#[test]
fn artifact_schemas_keep_non_overlapping_authority() {
    let specification = struct_body(PROJECT_MODEL, "ProjectSpecification");
    let lock = struct_body(PROJECT_MODEL, "ProjectLock");
    let component = struct_body(COMPONENT_CONTRACT, "Manifest");
    let device_profile = struct_body(DEVICE_PROFILE, "DeviceProfile");
    let audio_profile = struct_body(AUDIO_PROFILE_OWNER, "AudioProfile");
    let live_project = struct_body(LIVE_PROJECT, "Project");

    let authority = BTreeMap::from([
        (
            "project specification",
            &[
                "module_roots",
                "components",
                "device_profile_roots",
                "audio_profile_roots",
                "assets",
                "adapters",
                "native_packages",
            ][..],
        ),
        (
            "project lock",
            &[
                "specification_sha256",
                "content_sha256",
                "component_sha256",
                "manifest_sha256",
            ][..],
        ),
        ("component manifest", &["transforms", "generator"][..]),
        (
            "device and audio profiles",
            &[
                "identity",
                "ports",
                "channel_layout",
                "output",
                "input",
                "fallback",
            ][..],
        ),
        (
            "neume_live::Project",
            &[
                "transport",
                "tracks",
                "groups",
                "click",
                "synth_programs",
                "meter",
            ][..],
        ),
    ]);

    let mut claimed = BTreeMap::new();
    for (owner, fields) in &authority {
        for field in *fields {
            assert_eq!(
                claimed.insert(*field, *owner),
                None,
                "field `{field}` has more than one authority"
            );
        }
    }

    assert_fields(
        specification,
        "project specification",
        authority["project specification"],
    );
    assert_fields(lock, "project lock", &["specification_sha256"]);
    assert_fields(
        PROJECT_MODEL,
        "project lock's resolved content types",
        &["content_sha256", "component_sha256", "manifest_sha256"],
    );
    assert_fields(
        component,
        "component manifest",
        authority["component manifest"],
    );
    assert_fields(
        device_profile,
        "device profile",
        &["identity", "ports", "channel_layout"],
    );
    assert_fields(
        audio_profile,
        "audio profile owner",
        &["output", "input", "fallback"],
    );
    assert_fields(
        live_project,
        "neume_live::Project",
        authority["neume_live::Project"],
    );

    let mutable_session = [
        "transport",
        "tracks",
        "groups",
        "click",
        "synth_programs",
        "meter",
        "volume_db",
        "pan",
        "mute",
        "solo",
        "arm",
        "plugin_param_overrides",
    ];
    assert_absent(specification, "project specification", &mutable_session);
    assert_absent(lock, "project lock", &mutable_session);

    let declarative_project = [
        "module_roots",
        "components",
        "device_profile_roots",
        "audio_profile_roots",
        "assets",
        "adapters",
        "native_packages",
        "specification_sha256",
        "content_sha256",
        "component_sha256",
        "manifest_sha256",
    ];
    assert_absent(component, "component manifest", &declarative_project);
    assert_absent(device_profile, "device profile", &declarative_project);
    assert_absent(audio_profile, "audio profile owner", &declarative_project);
    assert_absent(live_project, "neume_live::Project", &declarative_project);
}

#[test]
fn audio_profile_dependency_direction_stays_at_application_edges() {
    assert!(
        !PROJECT_MANIFEST.contains("neume-rt"),
        "neume-project must verify opaque selected bytes without parsing audio profiles"
    );
    assert!(
        !LIVE_MANIFEST.contains("neume-project"),
        "neume-live must orchestrate parsed values without selecting project content"
    );
    assert!(
        CLI_MANIFEST.contains("neume-project") && CLI_MANIFEST.contains("neume-rt"),
        "the CLI application edge must compose project verification with audio-profile parsing"
    );
}
