"""Regression tests for GI interface dispatch in the Linux desktop lab."""
import time
import unittest
from unittest.mock import Mock, patch

import test_linux_desktop_snapshot as snapshot


class AccessibleWithText:
    def get_name(self):
        return "accessible name"

    def get_text_iface(self):
        return self

    def get_text(self):
        # Accessible.get_text() is not the Text interface's substring method.
        raise AssertionError("Accessible.get_text must not be used")


class LabelTests(unittest.TestCase):
    def test_explicit_text_interface_avoids_accessible_collision(self):
        accessible = AccessibleWithText()
        with patch.object(snapshot.Atspi.Text, "get_character_count", return_value=3) as count, \
                patch.object(snapshot.Atspi.Text, "get_text", return_value="abc") as read:
            self.assertEqual(list(snapshot.labels(accessible)), ["accessible name", "abc"])
            count.assert_called_once_with(accessible)
            read.assert_called_once_with(accessible, 0, 3)

    def test_zero_and_oversized_text_are_not_read(self):
        for length in (0, 1025):
            with self.subTest(length=length):
                accessible = AccessibleWithText()
                with patch.object(snapshot.Atspi.Text, "get_character_count", return_value=length), \
                        patch.object(snapshot.Atspi.Text, "get_text") as read:
                    self.assertEqual(list(snapshot.labels(accessible)), ["accessible name"])
                    read.assert_not_called()

    def test_no_text_interface_preserves_accessible_name(self):
        accessible = AccessibleWithText()
        accessible.get_text_iface = lambda: None
        with patch.object(snapshot.Atspi.Text, "get_text") as read:
            self.assertEqual(list(snapshot.labels(accessible)), ["accessible name"])
            read.assert_not_called()


class HashLabelTests(unittest.TestCase):
    def test_requires_the_complete_hash_in_a_single_label(self):
        expected = "0123456789abcdef" * 4
        self.assertTrue(snapshot.is_exact_hash(expected, expected))
        self.assertTrue(snapshot.is_exact_hash(expected[:32] + "\n" + expected[32:], expected))
        for label in (expected[:32], expected[32:], expected + "0", "tip: " + expected,
                      expected[:32] + " " + expected[32:], expected.upper()):
            with self.subTest(label=label):
                self.assertFalse(snapshot.is_exact_hash(label, expected))


class SearchResultTests(unittest.TestCase):
    @staticmethod
    def node(role, name="", children=()):
        element = Mock()
        element.get_role.return_value = role
        element.get_name.return_value = name
        element.get_text_iface.return_value = None
        element.get_child_count.return_value = len(children)
        element.get_child_at_index.side_effect = children.__getitem__
        element.get_state_set.return_value.contains.return_value = False
        return element

    def test_hash_and_search_marker_must_be_in_the_same_table_row(self):
        roles = snapshot.Atspi.Role
        expected = "0123456789abcdef" * 4
        hash_cell = self.node(roles.TABLE_CELL, expected)
        marker = self.node(roles.TABLE_CELL, "1 · Recherché")
        matched = self.node(roles.TABLE_ROW, children=(marker, hash_cell))
        unmarked = self.node(roles.TABLE_ROW, children=(hash_cell,))
        wrong_row = self.node(roles.TABLE_ROW, children=(marker,))
        for table, should_match in (
            (self.node(roles.TABLE, children=(matched,)), True),
            (self.node(roles.TABLE, children=(unmarked, wrong_row)), False),
            (matched, False),
        ):
            with self.subTest(should_match=should_match):
                self.assertEqual(snapshot.shows_search_result(table, time.monotonic() + 1, expected),
                                 should_match)


if __name__ == "__main__":
    unittest.main()
