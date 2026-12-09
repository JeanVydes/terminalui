//! Stable focus targets and preorder ranks.
use crate::Node;
use std::collections::HashMap;

/// Identity of a focusable node. Occurrence keeps duplicate host ids distinct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FocusTarget {
    pub(super) id: String,
    occurrence: usize,
}

pub(super) fn count_focusable(node: &Node) -> usize {
    if node.hidden {
        return 0;
    }
    usize::from(node.view.focusable() && !node.blocks_interaction())
        + node
            .view
            .children()
            .iter()
            .map(count_focusable)
            .sum::<usize>()
}

pub(super) fn collect_focusable<'a>(node: &'a Node, out: &mut Vec<&'a str>) {
    if node.hidden {
        return;
    }
    if node.view.focusable() && !node.blocks_interaction() {
        out.push(&node.id);
    }
    for child in node.view.children() {
        collect_focusable(child, out);
    }
}

pub(super) fn find_focusable_mut_at<'a>(
    node: &'a mut Node,
    index: usize,
    counter: &mut usize,
) -> Option<&'a mut Node> {
    if node.hidden {
        return None;
    }
    if node.view.focusable() && !node.blocks_interaction() {
        if *counter == index {
            return Some(node);
        }
        *counter += 1;
    }
    for child in node.view.children_mut() {
        if let Some(found) = find_focusable_mut_at(child, index, counter) {
            return Some(found);
        }
    }
    None
}

pub(super) fn first_focus_target(node: &Node, id: &str) -> Option<FocusTarget> {
    find_focusable_target(node, id)
}

fn find_focusable_target(node: &Node, id: &str) -> Option<FocusTarget> {
    if node.hidden {
        return None;
    }
    if node.view.focusable() && !node.blocks_interaction() && node.id() == id {
        return Some(FocusTarget {
            id: id.to_owned(),
            occurrence: 0,
        });
    }
    for child in node.view.children() {
        if let Some(target) = find_focusable_target(child, id) {
            return Some(target);
        }
    }
    None
}

pub(super) fn focus_index_for(node: &Node, target: &FocusTarget) -> Option<usize> {
    let mut counter = 0;
    let mut occurrence = 0;
    find_focus_index(node, target, &mut counter, &mut occurrence)
}

fn find_focus_index(
    node: &Node,
    target: &FocusTarget,
    counter: &mut usize,
    occurrence: &mut usize,
) -> Option<usize> {
    if node.hidden {
        return None;
    }
    if node.view.focusable() && !node.blocks_interaction() {
        if node.id == target.id {
            if *occurrence == target.occurrence {
                return Some(*counter);
            }
            *occurrence += 1;
        }
        *counter += 1;
    }
    for child in node.view.children() {
        if let Some(found) = find_focus_index(child, target, counter, occurrence) {
            return Some(found);
        }
    }
    None
}

pub(super) fn focus_target_at(node: &Node, index: usize) -> Option<FocusTarget> {
    let mut counter = 0;
    let mut occurrences = HashMap::<String, usize>::new();
    target_at(node, index, &mut counter, &mut occurrences)
}

fn target_at(
    node: &Node,
    index: usize,
    counter: &mut usize,
    occurrences: &mut HashMap<String, usize>,
) -> Option<FocusTarget> {
    if node.hidden {
        return None;
    }
    if node.view.focusable() && !node.blocks_interaction() {
        if *counter == index {
            let occurrence = occurrences.entry(node.id.clone()).or_default();
            return Some(FocusTarget {
                id: node.id.clone(),
                occurrence: *occurrence,
            });
        }
        *counter += 1;
        *occurrences.entry(node.id.clone()).or_default() += 1;
    }
    for child in node.view.children() {
        if let Some(target) = target_at(child, index, counter, occurrences) {
            return Some(target);
        }
    }
    None
}
