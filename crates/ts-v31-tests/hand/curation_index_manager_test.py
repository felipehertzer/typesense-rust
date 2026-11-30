"""Hand edits of the curation_index_manager_test draft: (test, old, new), or (test, None, port) for a whole test."""
EDITS = []

# `contains_set_name` takes a const reference in C++.
EDITS += [("BasicSetOperations", "contains_set_name(all_sets,", "contains_set_name(&all_sets,"),
          ("BasicSetOperations", "contains_set_name(all_sets_after,", "contains_set_name(&all_sets_after,")]
