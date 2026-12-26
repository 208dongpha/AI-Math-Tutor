use std::collections::BTreeMap;

use tutor_core::tutor::{
    TutorSelection, TutorSelectionError, built_in_tutor_catalog, select_next_tutor_item,
};

const CONCEPT_IDS: [&str; 12] = [
    "algebraic-manipulation",
    "limits-and-continuity",
    "function-composition",
    "derivative-definition",
    "power-rule",
    "sum-and-constant-rules",
    "trigonometric-derivatives",
    "exponential-logarithmic-derivatives",
    "product-rule",
    "quotient-rule",
    "chain-rule",
    "implicit-differentiation",
];

fn mastery(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs
        .iter()
        .map(|(concept_id, probability)| ((*concept_id).to_string(), *probability))
        .collect()
}

fn selected_item(
    catalog: &tutor_core::tutor::TutorCatalog,
    probabilities: &BTreeMap<String, f64>,
    previous_item_id: Option<&str>,
) -> (String, String) {
    match select_next_tutor_item(catalog, probabilities, previous_item_id).expect("tutor selection")
    {
        TutorSelection::Item {
            item_id,
            concept_id,
        } => (item_id, concept_id),
        TutorSelection::Complete => panic!("expected an item, got Complete"),
    }
}

#[test]
fn fresh_profile_starts_at_algebraic_manipulation() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    assert_eq!(
        selected_item(&catalog, &BTreeMap::new(), None),
        (
            "algebra-expand-square".to_string(),
            "algebraic-manipulation".to_string()
        )
    );
    assert_eq!(
        selected_item(&catalog, &BTreeMap::new(), Some("limit-removable-hole")),
        (
            "algebra-expand-square".to_string(),
            "algebraic-manipulation".to_string()
        )
    );
}

#[test]
fn selects_lowest_mastery_eligible_skill_with_concept_id_tie_break() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");

    let tied = mastery(&[
        ("algebraic-manipulation", 0.95),
        ("limits-and-continuity", 0.4),
        ("function-composition", 0.4),
    ]);
    assert_eq!(
        selected_item(&catalog, &tied, None),
        (
            "composition-evaluate-at-point".to_string(),
            "function-composition".to_string()
        )
    );

    let lower_limit = mastery(&[
        ("algebraic-manipulation", 0.95),
        ("limits-and-continuity", 0.4),
        ("function-composition", 0.5),
    ]);
    assert_eq!(
        selected_item(&catalog, &lower_limit, None),
        (
            "limit-removable-hole".to_string(),
            "limits-and-continuity".to_string()
        )
    );

    let mut later_tie = mastery(&[
        ("trigonometric-derivatives", 0.4),
        ("exponential-logarithmic-derivatives", 0.4),
    ]);
    for concept_id in CONCEPT_IDS {
        later_tie.entry(concept_id.to_string()).or_insert(0.95);
    }
    assert_eq!(
        selected_item(&catalog, &later_tie, None),
        (
            "exp-natural-derivative".to_string(),
            "exponential-logarithmic-derivatives".to_string()
        )
    );
}

#[test]
fn missing_mastery_uses_prior_and_threshold_is_inclusive() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");

    let only_algebra_mastered = mastery(&[("algebraic-manipulation", 0.95)]);
    assert_eq!(
        selected_item(&catalog, &only_algebra_mastered, None),
        (
            "composition-evaluate-at-point".to_string(),
            "function-composition".to_string()
        )
    );

    let mut just_below = mastery(&[("algebraic-manipulation", 0.9499)]);
    for concept_id in CONCEPT_IDS.into_iter().skip(1) {
        just_below.insert(concept_id.to_string(), 0.95);
    }
    assert_eq!(
        selected_item(&catalog, &just_below, None),
        (
            "algebra-expand-square".to_string(),
            "algebraic-manipulation".to_string()
        )
    );

    let all_at_threshold: BTreeMap<String, f64> = CONCEPT_IDS
        .into_iter()
        .map(|concept_id| (concept_id.to_string(), 0.95))
        .collect();
    assert_eq!(
        select_next_tutor_item(&catalog, &all_at_threshold, None).expect("selection"),
        TutorSelection::Complete
    );

    let mut implicit_unmastered: BTreeMap<String, f64> = all_at_threshold;
    implicit_unmastered.insert("implicit-differentiation".to_string(), 0.9);
    assert_eq!(
        selected_item(&catalog, &implicit_unmastered, None),
        (
            "implicit-circle-slope".to_string(),
            "implicit-differentiation".to_string()
        )
    );
}

#[test]
fn rotates_items_in_content_order_without_immediate_repeats_for_every_skill() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");

    for concept in catalog.concepts() {
        let mut probabilities: BTreeMap<String, f64> = CONCEPT_IDS
            .into_iter()
            .map(|concept_id| (concept_id.to_string(), 0.95))
            .collect();
        probabilities.insert(concept.id.clone(), 0.4);
        let expected_ids: Vec<String> = catalog
            .items_for_concept(&concept.id)
            .map(|item| item.id.clone())
            .collect();
        assert!(expected_ids.len() >= 2);

        let mut previous: Option<String> = None;
        for step in 0..6 {
            let expected_id = &expected_ids[step % expected_ids.len()];
            let (item_id, concept_id) =
                selected_item(&catalog, &probabilities, previous.as_deref());
            assert_eq!(concept_id, concept.id);
            assert_eq!(&item_id, expected_id);
            assert_ne!(
                previous.as_deref(),
                Some(item_id.as_str()),
                "skill {} repeated item {item_id} immediately",
                concept.id
            );
            previous = Some(item_id);
        }
    }

    let fresh = BTreeMap::new();
    let first = selected_item(&catalog, &fresh, None).0;
    let second = selected_item(&catalog, &fresh, Some(&first)).0;
    assert_ne!(first, second);
}

#[test]
fn rejects_invalid_mastery_probabilities() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    assert_eq!(
        select_next_tutor_item(
            &catalog,
            &mastery(&[("algebraic-manipulation", -0.01)]),
            None
        ),
        Err(TutorSelectionError::InvalidMastery {
            concept_id: "algebraic-manipulation".to_string(),
            value: -0.01,
        })
    );
    let invalid = select_next_tutor_item(
        &catalog,
        &mastery(&[("limits-and-continuity", f64::NAN)]),
        None,
    );
    assert!(matches!(
        invalid,
        Err(TutorSelectionError::InvalidMastery { concept_id, value })
            if concept_id == "limits-and-continuity" && value.is_nan()
    ));
}
