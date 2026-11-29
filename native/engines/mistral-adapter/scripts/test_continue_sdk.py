import unittest
from continue_sdk import ready


class AdmissionTests(unittest.TestCase):
    def test_requires_all_admission_conditions(self):
        minimum = 12 * 1024**3
        self.assertTrue(ready(minimum, True, False))
        self.assertFalse(ready(minimum - 1, True, False))
        self.assertFalse(ready(minimum, False, False))
        self.assertFalse(ready(minimum, True, True))
        self.assertFalse(ready(minimum, True, None))


if __name__ == '__main__':
    unittest.main()
