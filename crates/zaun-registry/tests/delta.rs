//! The permission delta between two manifests (display only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use zaun_community_protocol::bits::Permissions;
use zaun_community_protocol::command::object::Manifest;
use zaun_registry::delta::{is_empty, permission_delta};
use zaun_registry::spec::{CapabilityFlag, Change};

fn manifest(json: &str) -> Manifest {
    serde_json::from_str(json).unwrap()
}

#[test]
fn every_field_of_the_delta() {
    let old = manifest(
        r#"{"app_id":"a.b","version":"1.0.0","name":"A","permissions":"65537",
        "capabilities":{"timers":true,"storage_bytes":10,"network":["a.example","b.example"]},
        "events":["messages"],"config":{"old":{"description":"Old"}},
        "limits":{"memory_bytes":100},"update_url":"https://r.example/catalog.json"}"#,
    );
    let new = manifest(
        r#"{"app_id":"a.b","version":"1.1.0","name":"A","permissions":"196608",
        "capabilities":{"voice":true,"storage_bytes":20,"network":["b.example","c.example"],
            "local_network":["127.0.0.1:8080"]},
        "events":["reactions"],"config":{"token":{"description":"Token","secret":true}},
        "limits":{"memory_bytes":200,"cpu_ms":50}}"#,
    );
    let d = permission_delta(&"1.0.0".parse().unwrap(), &old, &new);
    assert_eq!(d.from.as_str(), "1.0.0");
    assert_eq!(d.permissions_added, Permissions::READ_MESSAGE_HISTORY);
    assert_eq!(d.permissions_removed, Permissions::VIEW_CHANNEL);
    assert_eq!(d.capabilities_added, [CapabilityFlag::Voice]);
    assert_eq!(d.capabilities_removed, [CapabilityFlag::Timers]);
    assert_eq!(d.network_added, ["c.example"]);
    assert_eq!(d.network_removed, ["a.example"]);
    assert_eq!(d.local_network_added, ["127.0.0.1:8080"]);
    assert_eq!(
        (d.events_added.as_slice(), d.events_removed.as_slice()),
        (&["reactions".to_owned()][..], &["messages".to_owned()][..])
    );
    assert_eq!(d.storage_bytes, Some(Change { from: 10, to: 20 }));
    assert_eq!(d.config_added.len(), 1);
    assert!(d.config_added[0].secret);
    assert_eq!(d.config_removed, ["old"]);
    assert_eq!(
        d.memory_bytes,
        Some(Change {
            from: Some(100),
            to: Some(200)
        })
    );
    assert_eq!(
        d.cpu_ms,
        Some(Change {
            from: None,
            to: Some(50)
        })
    );
    assert_eq!(d.update_url.as_ref().unwrap().to, None);
    assert!(d.widens());
    let same = permission_delta(&"1.0.0".parse().unwrap(), &old, &old);
    assert!(is_empty(&same) && !same.widens());
    let json = serde_json::to_value(&same).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"from": "1.0.0"}),
        "unchanged fields are left out"
    );
}
