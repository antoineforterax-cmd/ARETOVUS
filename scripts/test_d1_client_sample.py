"""Deterministic checks for the D1 Linux process teardown window."""
import subprocess
import unittest
from unittest.mock import Mock, patch

import d1_isolated_node_sync_profile as profile


class ClientSampleTests(unittest.TestCase):
    def setUp(self):
        self.client = Mock(pid=42)

    def test_complete_sample_never_waits(self):
        with patch.object(profile, "resident_bytes", return_value=4096), \
                patch.object(profile, "cpu_seconds", return_value=0.25):
            self.assertEqual(profile.sample_client(self.client), (4096, 0.25))
        self.client.wait.assert_not_called()

    def test_exit_visible_only_after_poll(self):
        self.client.poll.return_value = None
        self.client.wait.return_value = 0
        with patch.object(profile, "resident_bytes", side_effect=RuntimeError("RSS missing")):
            self.assertIsNone(profile.sample_client(self.client))
        self.client.wait.assert_called_once_with(timeout=0.1)

    def test_live_process_with_missing_rss_still_fails(self):
        self.client.wait.side_effect = subprocess.TimeoutExpired("sync", 0.1)
        with patch.object(profile, "resident_bytes", side_effect=RuntimeError("RSS missing")):
            with self.assertRaisesRegex(RuntimeError, "RSS missing"):
                profile.sample_client(self.client)

    def test_exit_between_rss_and_cpu_discards_partial_sample(self):
        self.client.wait.return_value = 1
        with patch.object(profile, "resident_bytes", return_value=4096), \
                patch.object(profile, "cpu_seconds", side_effect=ProcessLookupError):
            self.assertIsNone(profile.sample_client(self.client))
        self.client.wait.assert_called_once_with(timeout=0.1)

    def test_unrelated_io_errors_propagate(self):
        with patch.object(profile, "resident_bytes", side_effect=PermissionError):
            with self.assertRaises(PermissionError):
                profile.sample_client(self.client)
        self.client.wait.assert_not_called()


if __name__ == "__main__":
    unittest.main()
