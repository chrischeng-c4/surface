//! Merging clusters takes in every earlier glyph of the first cluster, as
//! HarfBuzz does.

use rustybuzz::{BufferClusterLevel, Direction, Face, UnicodeBuffer};

#[test]
fn a_merge_reaches_back_to_the_start_of_its_cluster() {
    let face = Face::from_slice(include_bytes!("../assets/Tuffy.ttf"), 0).unwrap();
    let mut buffer = UnicodeBuffer::new();
    // Two marks that sort by combining class, which merges their clusters.
    // The first shares its cluster with the letter before them.
    buffer.add('a', 5);
    buffer.add('\u{315}', 5);
    buffer.add('\u{316}', 3);
    buffer.set_direction(Direction::LeftToRight);
    buffer.set_cluster_level(BufferClusterLevel::MonotoneCharacters);
    let shaped = rustybuzz::shape(&face, &[], buffer);
    let clusters: Vec<u32> = shaped.glyph_infos().iter().map(|g| g.cluster).collect();
    assert_eq!(clusters, [3, 3, 3]);
}
