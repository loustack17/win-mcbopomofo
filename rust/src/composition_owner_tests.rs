//! Which client the composing state belongs to, and the texts kept for the others.

use super::*;

const FIRST: u64 = 1;
const SECOND: u64 = 2;

#[test]
fn client_zero_owns_at_first_and_nothing_is_kept() {
    let mut owner = CompositionOwner::default();

    assert!(owner.is(0));
    assert!(!owner.is(FIRST));
    assert_eq!(owner.take_text(0), "");
    assert_eq!(owner.take_text(FIRST), "");
}

#[test]
fn the_client_that_takes_over_owns() {
    let mut owner = CompositionOwner::default();

    owner.hand_over(FIRST, "");
    assert!(owner.is(FIRST));
    owner.hand_over(SECOND, "a");
    assert!(owner.is(SECOND));
    assert!(!owner.is(FIRST));
}

#[test]
fn finished_text_goes_to_its_client_once() {
    let mut owner = CompositionOwner::default();
    owner.hand_over(FIRST, "");
    owner.hand_over(SECOND, "a");

    assert_eq!(owner.take_text(SECOND), "");
    assert_eq!(owner.take_text(FIRST), "a");
    assert_eq!(owner.take_text(FIRST), "");
}

#[test]
fn each_client_gets_its_own_text() {
    let mut owner = CompositionOwner::default();
    owner.hand_over(FIRST, "");
    owner.hand_over(SECOND, "a");
    owner.hand_over(FIRST, "b");

    assert_eq!(owner.take_text(FIRST), "a");
    assert_eq!(owner.take_text(SECOND), "b");
}

#[test]
fn texts_of_one_client_are_taken_oldest_first() {
    let mut owner = CompositionOwner::default();
    owner.hand_over(FIRST, "");
    owner.hand_over(SECOND, "a");
    owner.hand_over(FIRST, "");
    owner.hand_over(SECOND, "b");

    assert_eq!(owner.take_text(FIRST), "a");
    assert_eq!(owner.take_text(FIRST), "b");
    assert_eq!(owner.take_text(FIRST), "");
}

#[test]
fn only_the_latest_texts_are_kept() {
    const CLIENTS: u64 = 18;
    let mut owner = CompositionOwner::default();
    owner.hand_over(1, "");
    for client in 2..=CLIENTS {
        owner.hand_over(client, "a");
    }

    // All but the last were finished; the oldest one has been dropped.
    assert_eq!(owner.take_text(1), "");
    assert_eq!(owner.take_text(2), "a");
    assert_eq!(owner.take_text(CLIENTS - 1), "a");
}

#[test]
fn empty_text_is_not_kept_and_pushes_out_no_other() {
    let mut owner = CompositionOwner::default();
    owner.hand_over(1, "");
    // Sixteen texts, for clients 1 to 16.
    for client in 2..=17 {
        owner.hand_over(client, "a");
    }
    owner.hand_over(18, "");
    owner.hand_over(19, "");

    assert_eq!(owner.take_text(17), "");
    assert_eq!(owner.take_text(18), "");
    assert_eq!(owner.take_text(1), "a");
}

#[test]
fn handing_over_to_the_owner_without_text_changes_nothing() {
    let mut owner = CompositionOwner::default();
    owner.hand_over(FIRST, "");
    owner.hand_over(SECOND, "a");

    owner.hand_over(SECOND, "");

    assert!(owner.is(SECOND));
    assert_eq!(owner.take_text(SECOND), "");
    assert_eq!(owner.take_text(FIRST), "a");
}

/// Old DLLs send no client id, which reads as zero.
#[test]
fn client_zero_is_handled_like_any_other() {
    let mut owner = CompositionOwner::default();

    owner.hand_over(FIRST, "a");
    assert!(!owner.is(0));
    owner.hand_over(0, "b");

    assert!(owner.is(0));
    assert_eq!(owner.take_text(0), "a");
    assert_eq!(owner.take_text(0), "");
    assert_eq!(owner.take_text(FIRST), "b");
}
