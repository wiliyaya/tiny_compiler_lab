use std::collections::HashSet;

use crate::char_set::CharSetManager;
use crate::test2::{DriverType, Edge, Graph, StateType, closure, generate_basic_nfa, product};
use crate::test3::nfa_to_dfa;

fn char_set_matches(char_sets: &CharSetManager, char_set_id: i32, input: char) -> bool {
    char_sets.p_char_set_table.iter().any(|segment| {
        segment.index_id == char_set_id && input >= segment.from_char && input <= segment.to_char
    })
}

fn edge_matches_char(edge: &Edge, input: char, char_sets: &CharSetManager) -> bool {
    match edge.driver_type {
        DriverType::Null => false,
        DriverType::Char => edge.driver_id == input as i32,
        DriverType::CharSet => char_set_matches(char_sets, edge.driver_id, input),
    }
}

fn dfa_accepts(dfa: &Graph, input: &str, char_sets: &CharSetManager) -> bool {
    let mut current_state = 0;

    for input_char in input.chars() {
        let next_state = dfa.edge_table.iter().find_map(|edge| {
            if edge.from_state == current_state && edge_matches_char(edge, input_char, char_sets) {
                Some(edge.next_state)
            } else {
                None
            }
        });

        match next_state {
            Some(state) => current_state = state,
            None => return false,
        }
    }

    dfa.state_table
        .iter()
        .any(|state| state.state_id == current_state && state.state_type == StateType::Match)
}

fn expand_char_set_edges(nfa: &Graph, char_sets: &CharSetManager) -> Graph {
    let mut edge_table = Vec::new();

    for edge in &nfa.edge_table {
        if edge.driver_type != DriverType::CharSet {
            edge_table.push(edge.clone());
            continue;
        }

        for segment in char_sets
            .p_char_set_table
            .iter()
            .filter(|segment| segment.index_id == edge.driver_id)
        {
            for input in segment.from_char..=segment.to_char {
                edge_table.push(Edge {
                    from_state: edge.from_state,
                    next_state: edge.next_state,
                    driver_id: input as i32,
                    driver_type: DriverType::Char,
                });
            }
        }
    }

    Graph {
        graph_id: nfa.graph_id,
        num_of_states: nfa.num_of_states,
        edge_table,
        state_table: nfa.state_table.clone(),
    }
}

fn build_abb_dfa() -> (Graph, CharSetManager) {
    let mut char_sets = CharSetManager::new();

    // r1: a | b
    let ab_char_set_id = char_sets.union_chars('a', 'b');

    // r2: (a | b)*
    let ab_nfa = generate_basic_nfa(DriverType::CharSet, ab_char_set_id, 1);
    let ab_star_nfa = closure(&ab_nfa, 2);

    // r3: (a | b)* .
    let a_nfa = generate_basic_nfa(DriverType::Char, 'a' as i32, 3);
    let r3 = product(&ab_star_nfa, &a_nfa, 4);

    // r4: (a | b)*a .
    let b1_nfa = generate_basic_nfa(DriverType::Char, 'b' as i32, 5);
    let r4 = product(&r3, &b1_nfa, 6);

    // r5: (a | b)*ab .
    let b2_nfa = generate_basic_nfa(DriverType::Char, 'b' as i32, 7);
    let r5 = product(&r4, &b2_nfa, 8);

    let r5_with_literal_edges = expand_char_set_edges(&r5, &char_sets);

    (nfa_to_dfa(&r5_with_literal_edges, 9), char_sets)
}

#[test]
fn char_set_union_contains_a_and_b() {
    let mut char_sets = CharSetManager::new();
    let id = char_sets.union_chars('a', 'b');

    assert!(char_set_matches(&char_sets, id, 'a'));
    assert!(char_set_matches(&char_sets, id, 'b'));
    assert!(!char_set_matches(&char_sets, id, 'c'));
}

#[test]
fn ab_star_abb_accepts_expected_strings() {
    let (dfa, char_sets) = build_abb_dfa();

    for input in ["abb", "aabb", "babb", "ababb", "bbabb", "aababb"] {
        assert!(
            dfa_accepts(&dfa, input, &char_sets),
            "expected DFA to accept {input:?}"
        );
    }
}

#[test]
fn ab_star_abb_rejects_expected_strings() {
    let (dfa, char_sets) = build_abb_dfa();

    for input in ["", "a", "b", "ab", "ba", "abba", "baba", "abbb"] {
        assert!(
            !dfa_accepts(&dfa, input, &char_sets),
            "expected DFA to reject {input:?}"
        );
    }
}

#[test]
fn ab_star_abb_language_matches_all_short_words() {
    let (dfa, char_sets) = build_abb_dfa();
    let alphabet = ['a', 'b'];

    let mut words = vec![String::new()];
    for _ in 0..7 {
        let previous = words.clone();
        for word in previous {
            for input in alphabet {
                let mut next = word.clone();
                next.push(input);
                words.push(next);
            }
        }
    }

    for input in words {
        let expected = input.ends_with("abb");
        let actual = dfa_accepts(&dfa, &input, &char_sets);

        assert_eq!(actual, expected, "language mismatch for input {input:?}");
    }
}

#[test]
fn e_closure_of_nfa_start_contains_reachable_null_states() {
    let nfa = generate_basic_nfa(DriverType::Char, 'a' as i32, 1);
    let closure = crate::test3::e_closure(&HashSet::from([0]), &nfa);

    assert_eq!(closure, HashSet::from([0]));
}
