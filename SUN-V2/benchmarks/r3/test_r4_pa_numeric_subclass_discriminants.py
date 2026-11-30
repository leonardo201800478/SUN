"""R4 characterization of exact-time subclass acceptance in P-A vs R2.

These tests preserve a candidate/oracle boundary observation. They do not alter
R2 or P-A and do not claim that Python subclass acceptance is prescribed by R1.
"""
from __future__ import annotations

import sys
import unittest
from fractions import Fraction
from pathlib import Path

R2_REFERENCE_PATH = Path(__file__).resolve().parents[2] / "verification" / "r2_reference"
sys.path.insert(0, str(R2_REFERENCE_PATH))

from microstep_reference import (  # noqa: E402
    MicrostepCode,
    make_cycle as r2_make_cycle,
)
from p_a_microsteps import AStepCode, make_cycle as p_a_make_cycle  # noqa: E402


class IntSubclass(int):
    """Integer subclass used only as a Python representation discriminator."""


class FractionSubclass(Fraction):
    """Fraction subclass used only as a Python representation discriminator."""


class R4NumericSubclassDiscriminants(unittest.TestCase):
    """Compare exact-time input acceptance without changing either model."""

    def compare(self, value):
        p_a = p_a_make_cycle(value, (("obligation", "cpu", False),))
        r2 = r2_make_cycle(value, (("obligation", "cpu", False),))
        return p_a, r2

    def test_builtin_int_is_accepted_by_both_models(self):
        p_a, r2 = self.compare(3)
        self.assertEqual(p_a.code, AStepCode.ADVANCED)
        self.assertEqual(r2.code, MicrostepCode.ADVANCED)

    def test_builtin_fraction_is_accepted_by_both_models(self):
        p_a, r2 = self.compare(Fraction(3, 5))
        self.assertEqual(p_a.code, AStepCode.ADVANCED)
        self.assertEqual(r2.code, MicrostepCode.ADVANCED)

    def test_int_subclass_is_rejected_by_p_a_but_accepted_by_r2(self):
        p_a, r2 = self.compare(IntSubclass(3))
        self.assertEqual(p_a.code, AStepCode.INVALID_INPUT)
        self.assertEqual(r2.code, MicrostepCode.ADVANCED)

    def test_fraction_subclass_is_rejected_by_p_a_but_accepted_by_r2(self):
        p_a, r2 = self.compare(FractionSubclass(3, 5))
        self.assertEqual(p_a.code, AStepCode.INVALID_INPUT)
        self.assertEqual(r2.code, MicrostepCode.ADVANCED)


if __name__ == "__main__":
    unittest.main(verbosity=2)
