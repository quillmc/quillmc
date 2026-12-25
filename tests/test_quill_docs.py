"""docs/quill is generated from the Quill sources; --check fails when it drifts."""

import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class QuillDocsTests(unittest.TestCase):
    def test_generated_docs_match_sources(self):
        result = subprocess.run(
            [sys.executable, str(ROOT / "tools/quill_docs.py"), "--check"],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
