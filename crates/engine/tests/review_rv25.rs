#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV25 (review 2026-12-23): the picture store (the browser's pictures)
//! drops its oldest pictures when full, not all of them. Its own test
//! binary: the store is one per process.

use rustfig_engine::import::{store_picture, stored_picture};

#[test]
fn a_full_store_drops_the_oldest() {
    for i in 0..70 {
        store_picture(&format!("rv25-{i}.png"), vec![0; 10]).unwrap();
    }
    // 64 kept: the first six went.
    assert!(stored_picture("rv25-0.png").is_none());
    assert!(stored_picture("rv25-5.png").is_none());
    assert!(stored_picture("rv25-6.png").is_some());
    assert!(stored_picture("rv25-69.png").is_some());
    // Stored again under a folder: the same name, replaced and newest.
    store_picture("dir/rv25-6.png", vec![1; 3]).unwrap();
    assert_eq!(stored_picture("rv25-6.png").unwrap().len(), 3);
    store_picture("rv25-new.png", vec![0; 10]).unwrap();
    assert!(stored_picture("rv25-6.png").is_some(), "the newest stays");
    assert!(stored_picture("rv25-7.png").is_none(), "the oldest went");
}
