"""No-network tests for the real-upstream BrowserGym comparison harness."""
import importlib.util
import json
import os
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("bench", Path(__file__).with_name("benchmark.py"))
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

class BrowserGymContractTests(unittest.TestCase):
    def test_observed_bids_only_interactive_and_numeric(self):
        snapshot = """[11] button 'First'\n[12] generic 'ignore'\n[13] link 'Next'\n[44] button 'Other'\n[13] link 'Same'"""
        self.assertEqual(bench.observed_bids(snapshot), ["11", "13", "44"])

    def test_valid_model_choice_is_exact_observed_bid(self):
        self.assertEqual(bench.checked_proposal('{"bid":"11"}', ["11", "12"]), "11")
        for proposal in ('{"bid":"13"}', '{"bid":11}', '{"bid":"11","code":"print(1)"}',
                         '{"script":"click(11)"}', 'not json', '{"bid":"11"} garbage'):
            with self.subTest(proposal=proposal):
                with self.assertRaises((ValueError, TypeError, json.JSONDecodeError)):
                    bench.checked_proposal(proposal, ["11", "12"])

    def test_only_external_reward_can_pass(self):
        good = [{"model_selected":True,"allowed_observed_bid":True}]
        self.assertTrue(bench.independent_pass(good,1.0,True,False))
        self.assertFalse(bench.independent_pass(good,0.0,True,False))
        self.assertFalse(bench.independent_pass(good,1.0,False,False))
        self.assertFalse(bench.independent_pass(good,1.0,True,True))
        self.assertFalse(bench.independent_pass([],1.0,True,False))
        self.assertFalse(bench.independent_pass(
            [{"model_selected":False,"allowed_observed_bid":True}],1.0,True,False))
        self.assertFalse(bench.independent_pass(
            [{"model_selected":True,"allowed_observed_bid":False}],1.0,True,False))

    def test_multistep_case_needs_two_actions_and_observed_change(self):
        unchanged = {"model_selected":True,"allowed_observed_bid":True,"observed_changed":False}
        changed = {"model_selected":True,"allowed_observed_bid":True,"observed_changed":True}
        self.assertFalse(bench.independent_pass([changed],1.0,True,False,
                          required_steps=2,require_change=True))
        self.assertFalse(bench.independent_pass([unchanged,unchanged],1.0,True,False,
                          required_steps=2,require_change=True))
        self.assertTrue(bench.independent_pass([unchanged,changed],1.0,True,False,
                         required_steps=2,require_change=True))

    def test_default_is_not_authorized_on_user_machine(self):
        with patch.dict(os.environ,{"GITHUB_ACTIONS":"false",
                                      "LUCIA_UPSTREAM_AUTONOMY_TEST":"1"}):
            with self.assertRaises(RuntimeError):
                bench.require_ci()

    def test_mismatched_model_rejected_before_dependency_lookup(self):
        with patch.dict(os.environ,{"GITHUB_ACTIONS":"true",
                                      "LUCIA_UPSTREAM_AUTONOMY_TEST":"1",
                                      "LUCIA_OLLAMA_MODEL":"unreviewed"}):
            with self.assertRaises(RuntimeError):
                bench.require_ci()

if __name__ == "__main__":
    unittest.main()
