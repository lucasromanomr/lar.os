"""Offline checks for the maintainer command that updates the Store directory."""

from importlib import import_module
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

directory = import_module("refresh-store-directory")


def release(tag, date="2026-12-02", **changes):
    return {"tag_name": tag, "published_at": date, "draft": False, "prerelease": False, **changes}


class DirectoryTests(unittest.TestCase):
    def test_rejects_preview_labels_even_when_upstream_marks_them_latest(self):
        for tag in ["v1.0.1-alpha.4", "v7.0.0-beta.3", "1.0rc1", "preview-2", "nightly"]:
            self.assertFalse(directory.stable(release(tag)))
        self.assertFalse(directory.stable(release("v1.0", prerelease=True)))
        self.assertFalse(directory.stable(release("v1.0", draft=True)))
        self.assertFalse(directory.stable(release("v1.0", name="Preview 1")))
        self.assertTrue(directory.stable(release("v2.4.1.2_stable_2026-11-30")))

    def test_picks_the_most_recent_stable_publication(self):
        choices = [release("v1", "2026-12-01"), release("v3-rc1"), release("v2")]
        with patch.object(directory, "fetch", side_effect=[choices[1], choices]):
            entry = directory.review({"repo": "owner/project"})
        self.assertEqual(entry["tag"], "v2")

    def test_failed_refresh_leaves_the_whole_snapshot_intact(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "directory.json"
            original = json.dumps({"apps": [{"repo": "test/one"}, {"repo": "test/two"}]})
            path.write_text(original, encoding="utf-8")
            with patch.object(directory, "SNAPSHOT", path), patch.object(directory, "fetch", side_effect=TimeoutError):
                with self.assertRaises(TimeoutError):
                    directory.main()
            self.assertEqual(path.read_text(encoding="utf-8"), original)


if __name__ == "__main__":
    unittest.main()
