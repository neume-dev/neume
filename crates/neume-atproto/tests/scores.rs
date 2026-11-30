//! Publication evidence from the canonical book scores.

use neume_app::document::DocumentSession;
use neume_atproto::{RevisionMetadata, check_identity, preview, verify_source};
use serde_json::{Value, json};

const CYCLE_FLOWER: &str =
    include_str!("../../../examples/book/cyclic-interlocking/cycle-flower.neu");
const YAMAN: &str = include_str!("../../../examples/book/hindustani/04-yaman-in-teental.neu");

fn draft(source: &str) -> Value {
    let mut document = DocumentSession::default();
    document.load(source, None).unwrap();
    preview(
        &document,
        &RevisionMetadata {
            composition: "at://did:plc:aaaaaaaaaaaaaaaaaaaaaaaa/org.neumelang.score.composition/3ltest2222222",
            created_at: "2026-11-29T12:00:00.000Z",
            license: "MIT",
            parent: None,
            remix_of: None,
        },
    )
    .unwrap()
}

#[test]
fn cycle_uses_the_structural_owner_not_the_transport_meter() {
    let record = draft(CYCLE_FLOWER);
    verify_source(&record, CYCLE_FLOWER.as_bytes()).unwrap();
    check_identity(&record).unwrap();
    let realization = &record["semantic"]["realizations"][0];
    assert_eq!(realization["structuralCycle"]["groups"], json!([8, 8]));
    assert_eq!(realization["structuralCycle"]["anchor"], 0);
    assert_eq!(realization["structuralCycle"]["pulseTicks"], 120);
    assert_eq!(realization["densitySectionCycles"], json!([3, 6, 3]));
    assert_eq!(realization["roles"].as_array().unwrap().len(), 4);
    for output in realization["outputs"].as_array().unwrap() {
        assert!(output["startTick"].is_number());
        assert!(
            realization["roles"]
                .as_array()
                .unwrap()
                .iter()
                .any(|role| { role["entity"] == output["entity"] })
        );
    }
}

#[test]
fn yaman_exact_source_and_registry_survive_a_preview_round_trip() {
    let mut record = draft(YAMAN);
    assert_eq!(record["semantic"]["tuning"], "sruti_22");
    assert_eq!(record["semantic"]["scale"], "yaman");
    assert_eq!(
        record["semantic"]["transportCycle"]["groups"],
        json!([4, 4, 4, 4])
    );
    assert!(
        record["semantic"]["parameters"]
            .as_array()
            .unwrap()
            .contains(&json!("gat.cutoff"))
    );
    assert!(record.get("parent").is_none());
    record["extension"] = json!({"nested": [null, 53, "kept"]});
    check_identity(&record).unwrap();
    verify_source(&record, YAMAN.as_bytes()).unwrap();
    assert!(verify_source(&record, CYCLE_FLOWER.as_bytes()).is_err());
    record["extension"] = json!(0.1);
    assert!(check_identity(&record).is_err());
}
