use super::*;

/// One tile stands for every copy, so removing it removes them all.
#[test]
fn a_deck_removal_follows_the_title_while_titles_fold() {
    assert_eq!(Write::RemoveFromDeck.pressed(), Write::RemoveFromDeck);
    crate::one_title::show(true);
    let (removal, watched) = (Write::RemoveFromDeck.pressed(), Write::Watched.pressed());
    crate::one_title::show(false);
    assert!(removal.propagates() && removal.fact() == ViewFact::LeftDeck);
    assert_eq!(watched, Write::Watched);
}
