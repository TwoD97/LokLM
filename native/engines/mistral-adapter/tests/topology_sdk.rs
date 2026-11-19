//! Requires an approved SDK compile slot, but never constructs a GPU device.
#![cfg(feature = "sdk")]
use mistralrs::{IsqType, Topology};

#[test]
fn topology_keeps_range_and_regex_precedence_without_device_initialization() {
    let topology = Topology::from_str(
        "0-4:\n  isq: Q4K\n2-4:\n  isq: Q6K\n'/ffn\\./':\n  isq: Q3K\n'/ffn\\.weight$/':\n  isq: Q8_0\n",
    ).unwrap();
    assert_eq!(topology.layer_for(1).unwrap().isq, Some(IsqType::Q4K));
    assert_eq!(topology.layer_for(2).unwrap().isq, Some(IsqType::Q6K));
    assert_eq!(
        topology
            .match_for_name("model.layers.2.ffn.weight")
            .unwrap()
            .isq,
        Some(IsqType::Q8_0)
    );
    assert!(
        topology
            .layers
            .iter()
            .flatten()
            .all(|entry| entry.device.is_none())
    );
    assert!(
        topology
            .patterns
            .iter()
            .all(|(_, entry)| entry.device.is_none())
    );
}

#[test]
fn topology_rejects_bad_ranges_regex_and_duplicate_yaml_keys() {
    for input in [
        "2-1:\n  isq: Q4K\n",
        "'/[/':\n  isq: Q4K\n",
        "0:\n  isq: Q4K\n0:\n  isq: Q6K\n",
        "0:\n  device: invalid-device\n",
    ] {
        assert!(Topology::from_str(input).is_err());
    }
}
